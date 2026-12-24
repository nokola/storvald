//! Which locals live in registers.
//!
//! Needed because a local in memory is read and written each time it is used:
//! that alone makes a loop twice as slow, and the code twice as long to make.

use rustc_hash::FxHashMap;

use super::maker::{Done, Maker};
use super::pointer::Pointer;
use super::shape::Shape;
use super::spot::{Spot, SpotForm};
use crate::steps::{DropWhat, End, LocalId, Operand, Part, Place, StepKind, Value};
use crate::world::TypeLayout;

impl<'db> Maker<'_, 'db> {
    /// By `LocalId`: whether something needs the local's address, or a part of
    /// it that no register has.
    pub fn locals_in_memory(&mut self, layouts: &[TypeLayout<'db>]) -> Done<Vec<bool>> {
        let mut in_memory: Vec<bool> = layouts.iter().map(|of| !self.shape(of).is_in_registers()).collect();
        let mut checked: FxHashMap<Place<'db>, ()> = FxHashMap::default();
        let steps = self.steps;
        for block in &steps.blocks {
            for step in &block.steps {
                self.span = step.span;
                let (to, value): (&Place<'db>, &Value<'db>) = match &step.kind {
                    StepKind::Set { to, value } => (to, value),
                    StepKind::SetFlag { .. } => continue,
                    StepKind::Intrinsic(call) => {
                        for place in call.args.iter().filter_map(place_of).chain([&call.to]) {
                            self.see_place(place, layouts, &mut in_memory, &mut checked)?;
                        }
                        continue;
                    }
                };
                self.see_place(to, layouts, &mut in_memory, &mut checked)?;
                if let Value::Address(place) = value
                    && !place.path.contains(&Part::Deref)
                {
                    in_memory[place.local.0 as usize] = true;
                }
                for place in places_of(value) {
                    self.see_place(place, layouts, &mut in_memory, &mut checked)?;
                }
            }
            self.span = block.end_span;
            let places: Vec<&Place<'db>> = match &block.end {
                End::Switch { value, .. } => place_of(value).into_iter().collect(),
                End::Drop { place, what, .. } => {
                    // The parts of a `Box` are reached through its address.
                    if *what == DropWhat::BoxMemory && !place.path.contains(&Part::Deref) {
                        in_memory[place.local.0 as usize] = true;
                    }
                    vec![place]
                }
                End::Call(call) => call.args.iter().filter_map(place_of).chain([&call.to]).collect(),
                End::Goto(_) | End::Return | End::Unreachable { .. } | End::Refused(_) => Vec::new(),
            };
            for place in places {
                self.see_place(place, layouts, &mut in_memory, &mut checked)?;
            }
        }
        Ok(in_memory)
    }

    /// Moves the local to memory when `place` is a part of it that has no
    /// register of its own.
    fn see_place(&mut self, place: &Place<'db>, layouts: &[TypeLayout<'db>], in_memory: &mut [bool], checked: &mut FxHashMap<Place<'db>, ()>) -> Done<()> {
        let local: usize = place.local.0 as usize;
        if place.path.is_empty() || in_memory[local] || checked.insert(place.clone(), ()).is_some() {
            return Ok(());
        }
        let whole: Shape = self.shape(&layouts[local]);
        let mut of: TypeLayout<'db> = layouts[local].clone();
        let mut variant = None;
        let mut at: u64 = 0;
        for part in &place.path {
            match part {
                // From here on it is about what the local points at.
                Part::Deref => break,
                Part::Field(field) => {
                    at += of.field_offset_bytes(*field);
                    of = self.world.field(&of, variant, *field)?;
                    variant = None;
                }
                Part::Variant(id) => {
                    of = self.world.variant_layout(&of, *id);
                    variant = Some(*id);
                    // The bytes are the whole's until a field is chosen.
                    continue;
                }
                Part::As(ty) => of = self.layout(*ty)?,
                Part::Index(_) | Part::IndexInside { .. } | Part::ConstantIndex { .. } | Part::Subslice { .. } => {
                    in_memory[local] = true;
                    return Ok(());
                }
            }
            if whole.piece(at, self.shape(&of)).is_none() {
                in_memory[local] = true;
                return Ok(());
            }
        }
        Ok(())
    }

    /// A new local's place, without a value.
    pub fn new_local(&mut self, of: TypeLayout<'db>, is_in_memory: bool) -> Done<Spot<'db>> {
        if !of.is_sized() {
            return Err(self.refuse_type("a local without a fixed size", &of));
        }
        let form: SpotForm = match self.shape(&of) {
            Shape::Nothing => SpotForm::At(Pointer::nowhere(of.align_bytes())),
            Shape::One(ty) if !is_in_memory => SpotForm::One(self.bcx.declare_var(ty), ty),
            Shape::Two(first, second, at) if !is_in_memory => SpotForm::Two(self.bcx.declare_var(first), self.bcx.declare_var(second), (first, second, at)),
            _ => SpotForm::At(self.stack_space(of.size_bytes(), of.align_bytes())?),
        };
        Ok(Spot { form, of, variant: None })
    }

    pub fn local(&self, id: LocalId) -> &Spot<'db> {
        &self.locals[id.0 as usize]
    }
}

fn place_of<'a, 'db>(operand: &'a Operand<'db>) -> Option<&'a Place<'db>> {
    match operand {
        Operand::Copy(place) | Operand::Move(place) => Some(place),
        Operand::Constant(_) => None,
    }
}

fn places_of<'a, 'db>(value: &'a Value<'db>) -> Vec<&'a Place<'db>> {
    match value {
        Value::Use(from) | Value::Repeat { item: from, .. } | Value::Cast { from, .. } | Value::Not(from) | Value::Negate(from) => place_of(from).into_iter().collect(),
        Value::Address(place) | Value::Len(place) | Value::Discriminant(place) => vec![place],
        Value::Binary { left, right, .. } => place_of(left).into_iter().chain(place_of(right)).collect(),
        Value::Aggregate { fields, .. } => fields.iter().filter_map(place_of).collect(),
    }
}
