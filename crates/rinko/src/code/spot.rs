//! Where a value is kept: a local in registers, or a place in memory.
//!
//! Follows `value_and_place.rs` of rustc_codegen_cranelift (MIT or Apache-2.0).

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{InstBuilder, Type, Value};
use cranelift_frontend::Variable;
use hir_def::EnumVariantId;
use hir_ty::next_solver::{Ty, TyKind};
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::{IntoKind, Ty as _};

use super::held::{Form, Held};
use super::maker::{Done, Maker};
use super::pointer::Pointer;
use super::shape::{Piece, Shape};
use crate::steps::{LocalId, Part, Place};
use crate::world::TypeLayout;

#[derive(Clone, Debug)]
pub(crate) struct Spot<'db> {
    pub form: SpotForm,
    pub of: TypeLayout<'db>,
    /// The enum's variant that a field is of.
    pub variant: Option<EnumVariantId>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SpotForm {
    One(Variable, Type),
    Two(Variable, Variable, (Type, Type, u32)),
    At(Pointer),
    /// With the length or the table of what is there.
    AtWide(Pointer, Value),
}

impl<'db> Spot<'db> {
    pub fn at(pointer: Pointer, of: TypeLayout<'db>) -> Spot<'db> {
        Spot { form: SpotForm::At(pointer), of, variant: None }
    }

    /// Its address, when it is in memory.
    pub fn pointer(&self) -> Option<Pointer> {
        match self.form {
            SpotForm::At(at) | SpotForm::AtWide(at, _) => Some(at),
            _ => None,
        }
    }

    fn shape(&self) -> Option<Shape> {
        match self.form {
            SpotForm::One(_, ty) => Some(Shape::One(ty)),
            SpotForm::Two(_, _, (first, second, at)) => Some(Shape::Two(first, second, at)),
            _ => None,
        }
    }
}

impl<'db> Maker<'_, 'db> {
    pub fn spot(&mut self, place: &Place<'db>) -> Done<Spot<'db>> {
        let mut spot: Spot<'db> = self.locals[place.local.0 as usize].clone();
        for part in &place.path {
            spot = self.step_into(spot, *part)?;
        }
        Ok(spot)
    }

    /// As `spot`, for a drop, which takes a reference: a field of a `packed`
    /// struct may be at an address that none can have, and is copied first.
    /// Nothing reads a dropped value again.
    pub fn spot_to_drop(&mut self, place: &Place<'db>) -> Done<Spot<'db>> {
        let mut spot: Spot<'db> = self.locals[place.local.0 as usize].clone();
        // What the address is a multiple of, by the types around the field.
        let mut align_bytes: u64 = u64::MAX;
        for part in &place.path {
            align_bytes = match part {
                Part::Deref => u64::MAX,
                _ => align_bytes.min(spot.of.align_bytes()),
            };
            spot = self.step_into(spot, *part)?;
        }
        let SpotForm::At(from) = spot.form else { return Ok(spot) };
        if spot.of.align_bytes() <= align_bytes || !self.world.needs_drop(spot.of.ty) {
            return Ok(spot);
        }
        let to: Pointer = self.stack_space(spot.of.size_bytes(), spot.of.align_bytes())?;
        self.write(to, &Held::at(from, spot.of.clone()))?;
        Ok(Spot::at(to, spot.of))
    }

    fn step_into(&mut self, spot: Spot<'db>, part: Part<'db>) -> Done<Spot<'db>> {
        match part {
            Part::Deref => {
                let pointer: Held<'db> = self.read(&spot);
                self.behind(&pointer)
            }
            Part::Field(field) => self.field_spot(&spot, field),
            Part::Variant(id) => {
                let of: TypeLayout<'db> = self.world.variant_layout(&spot.of, id);
                Ok(Spot { form: spot.form, of, variant: Some(id) })
            }
            Part::As(ty) => {
                let of: TypeLayout<'db> = self.world.layout(ty)?;
                self.part_of_spot(&spot, 0, of)
            }
            Part::Index(local) => {
                let index: Value = self.index(local)?;
                let (start, count, item) = self.items(&spot)?;
                self.check_index(index, count)?;
                self.item_spot(start, index, item)
            }
            Part::IndexInside { index, plus } => {
                let index: Value = self.index(index)?;
                let (start, _, item) = self.items(&spot)?;
                let start: Pointer = start.shifted(self, i64::from(plus) * item.size_bytes() as i64);
                self.item_spot(start, index, item)
            }
            Part::ConstantIndex { offset, from_end } => {
                let (start, count, item) = self.items(&spot)?;
                let size: u64 = item.size_bytes();
                let at: Pointer = match from_end {
                    false => start.plus(self, offset * size),
                    true => {
                        let index: Value = self.bcx.ins().iadd_imm_s(count, -(offset as i64));
                        return self.item_spot(start, index, item);
                    }
                };
                Ok(Spot::at(at, item))
            }
            Part::Subslice { from, to, from_end } => {
                let (from, to): (u64, u64) = (from.into(), to.into());
                let (start, count, item) = self.items(&spot)?;
                let at: Pointer = start.plus(self, from * item.size_bytes());
                let TyKind::Array(_, length) = spot.of.ty.kind() else {
                    let count: Value = match from_end {
                        true => self.bcx.ins().iadd_imm_s(count, -((from + to) as i64)),
                        false => self.usize(to - from),
                    };
                    return Ok(Spot { form: SpotForm::AtWide(at, count), ..spot });
                };
                let count: u64 = if from_end { self.world.usize_of(length)? - from - to } else { to - from };
                let ty: Ty<'db> = Ty::new_array(self.world.interner(), item.ty, count);
                Ok(Spot::at(at, self.world.layout(ty)?))
            }
        }
    }

    fn index(&mut self, local: LocalId) -> Done<Value> {
        let index: Held<'db> = self.read(&self.locals[local.0 as usize].clone());
        self.one(&index)
    }

    /// What a pointer points at.
    pub fn behind(&mut self, pointer: &Held<'db>) -> Done<Spot<'db>> {
        let ty: Ty<'db> = pointer.of.ty;
        let to: Ty<'db> = ty.builtin_deref(true).or_else(|| ty.boxed_ty()).ok_or_else(|| self.refuse_type("a place behind a value", &pointer.of))?;
        // A `Box` starts with its pointer. Its allocator may follow.
        let pointer: Held<'db> = match ty.is_box() {
            true => {
                let plain: Ty<'db> = Ty::new_ptr(self.world.interner(), to, Mutability::Mut);
                let plain: TypeLayout<'db> = self.world.layout(plain)?;
                self.part(pointer, pointer.of.field_offset_bytes(0), plain)?
            }
            false => pointer.clone(),
        };
        let of: TypeLayout<'db> = self.world.layout(to)?;
        let form: SpotForm = match self.shape(&pointer.of) {
            Shape::Two(..) => {
                let (address, extra): (Value, Value) = self.two(&pointer)?;
                SpotForm::AtWide(Pointer::new(address), extra)
            }
            _ => SpotForm::At(Pointer::new(self.one(&pointer)?)),
        };
        Ok(Spot { form, of, variant: None })
    }

    pub fn field_spot(&mut self, spot: &Spot<'db>, field: u32) -> Done<Spot<'db>> {
        let of: TypeLayout<'db> = self.world.field(&spot.of, spot.variant, field)?;
        let at: u64 = spot.of.field_offset_bytes(field);
        let SpotForm::AtWide(start, extra) = spot.form else { return self.part_of_spot(spot, at, of) };
        let start: Pointer = match of.ty.kind() {
            _ if of.is_sized() => return Ok(Spot::at(start.plus(self, at), of)),
            TyKind::Slice(_) | TyKind::Str => start.plus(self, at),
            _ => {
                // Where a field without a fixed alignment is depends on what
                // it holds.
                let (_, align): (Value, Value) = self.size_and_align(&of, Some(extra))?;
                let align: Value = self.packed(align, spot.of.ty);
                let at: Value = self.usize(at);
                let at: Value = self.round_up(at, align);
                start.plus_value(self, at)
            }
        };
        Ok(Spot { form: SpotForm::AtWide(start, extra), of, variant: None })
    }

    fn part_of_spot(&mut self, spot: &Spot<'db>, at: u64, of: TypeLayout<'db>) -> Done<Spot<'db>> {
        let part: Shape = self.shape(&of);
        let form: SpotForm = match (spot.form, spot.shape().and_then(|whole| whole.piece(at, part))) {
            (SpotForm::At(start), _) => SpotForm::At(start.plus(self, at)),
            (_, Some(Piece::Nothing)) => SpotForm::At(Pointer::nowhere(of.align_bytes())),
            (whole, Some(Piece::Whole)) => whole,
            (SpotForm::Two(first, _, (ty, _, _)), Some(Piece::First)) => SpotForm::One(first, ty),
            (SpotForm::Two(_, second, (_, ty, _)), Some(Piece::Second)) => SpotForm::One(second, ty),
            // `locals` keeps such a local in memory.
            _ => return Err(self.refuse_type("a part of a value in registers", &of)),
        };
        Ok(Spot { form, of, variant: None })
    }

    /// Where an array or a slice starts, how many items it has, and one item.
    pub fn items(&mut self, spot: &Spot<'db>) -> Done<(Pointer, Value, TypeLayout<'db>)> {
        match (spot.of.ty.kind(), spot.form) {
            (TyKind::Array(item, count), SpotForm::At(start)) => {
                let count: u64 = self.world.usize_of(count)?;
                Ok((start, self.usize(count), self.world.layout(item)?))
            }
            (TyKind::Slice(item), SpotForm::AtWide(start, count)) => Ok((start, count, self.world.layout(item)?)),
            (TyKind::Str, SpotForm::AtWide(start, count)) => {
                let byte: Ty<'db> = self.world.interner().default_types().types.u8;
                Ok((start, count, self.world.layout(byte)?))
            }
            _ => Err(self.refuse_type("items of a value", &spot.of)),
        }
    }

    pub fn item_spot(&mut self, start: Pointer, index: Value, item: TypeLayout<'db>) -> Done<Spot<'db>> {
        let bytes: Value = self.times(index, item.size_bytes());
        Ok(Spot::at(start.plus_value(self, bytes), item))
    }

    pub fn read(&mut self, spot: &Spot<'db>) -> Held<'db> {
        let form: Form = match spot.form {
            SpotForm::One(variable, _) => Form::One(self.bcx.use_var(variable)),
            SpotForm::Two(first, second, _) => Form::Two(self.bcx.use_var(first), self.bcx.use_var(second)),
            SpotForm::At(at) => Form::At(at),
            SpotForm::AtWide(at, extra) => Form::AtWide(at, extra),
        };
        let held = Held { form, of: spot.of.clone() };
        match (spot.form, self.shape(&spot.of)) {
            // The variable has the type of the local that this is a part of.
            (SpotForm::One(..), Shape::One(ty)) => match form {
                Form::One(value) => Held::one(self.as_type(value, ty), held.of),
                _ => held,
            },
            (SpotForm::Two(..), Shape::Two(first_ty, second_ty, _)) => match form {
                Form::Two(first, second) => Held::two(self.as_type(first, first_ty), self.as_type(second, second_ty), held.of),
                _ => held,
            },
            _ => self.in_registers(held),
        }
    }

    pub fn store(&mut self, to: &Spot<'db>, held: &Held<'db>) -> Done<()> {
        match to.form {
            SpotForm::At(at) => self.write(at, held),
            SpotForm::One(variable, ty) => {
                let held: Held<'db> = self.with_shape_of(held, &to.of)?;
                let value: Value = self.one(&held)?;
                let value: Value = self.as_type(value, ty);
                self.bcx.def_var(variable, value);
                Ok(())
            }
            SpotForm::Two(first, second, (first_ty, second_ty, _)) => {
                let held: Held<'db> = self.with_shape_of(held, &to.of)?;
                let values: (Value, Value) = self.two(&held)?;
                let one: Value = self.as_type(values.0, first_ty);
                let other: Value = self.as_type(values.1, second_ty);
                self.bcx.def_var(first, one);
                self.bcx.def_var(second, other);
                Ok(())
            }
            SpotForm::AtWide(..) => Err(self.refuse_type("a write of a value without a fixed size", &to.of)),
        }
    }

    /// A value of a type that lies in memory as `to` does, but may sit in
    /// registers in another way.
    fn with_shape_of(&mut self, held: &Held<'db>, to: &TypeLayout<'db>) -> Done<Held<'db>> {
        match self.shape(&held.of) == self.shape(to) {
            true => Ok(held.clone()),
            false => self.as_layout(held, to.clone()),
        }
    }

    /// The address of a place, with the length or the table when it has one.
    pub fn address_of(&mut self, spot: &Spot<'db>, pointer: TypeLayout<'db>) -> Done<Held<'db>> {
        match spot.form {
            SpotForm::At(at) => Ok(Held::one(at.address(self), pointer)),
            SpotForm::AtWide(at, extra) => Ok(Held::two(at.address(self), extra, pointer)),
            _ => Err(self.refuse_type("the address of a value in registers", &spot.of)),
        }
    }

    pub fn times(&mut self, count: Value, size_bytes: u64) -> Value {
        match size_bytes {
            1 => count,
            _ if size_bytes.is_power_of_two() => self.bcx.ins().ishl_imm_u(count, i64::from(size_bytes.trailing_zeros())),
            _ => self.bcx.ins().imul_imm_s(count, size_bytes as i64),
        }
    }

    pub fn round_up(&mut self, value: Value, align: Value) -> Value {
        let last: Value = self.bcx.ins().iadd_imm_s(align, -1);
        let up: Value = self.bcx.ins().iadd(value, last);
        let mask: Value = self.bcx.ins().ineg(align);
        self.bcx.ins().band(up, mask)
    }

    fn check_index(&mut self, index: Value, count: Value) -> Done<()> {
        if self.checks.is_written(self.span) {
            return Ok(());
        }
        let is_outside: Value = self.bcx.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, index, count);
        self.panic_if_outside(is_outside, index, count)
    }
}
