//! What the whole numbers and the addresses in a row of steps are, as sums of
//! what they were before: `list[at - 1]` and `list[at + 1]` are 2 apart.

use hir_ty::next_solver::{Ty, TyKind};
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::IntoKind;
use smallvec::{SmallVec, smallvec};

use super::super::locals::About;
use super::super::once::is_call_of;
use super::super::types::{type_of_operand, type_of_path};
use crate::steps::*;
use crate::world::World;

/// The value of a local, or of a field in one: the place, and the step that
/// set it, from 1 on. 0: it was set before the first step.
pub type Origin<'db> = (Place<'db>, u32);

/// Values times numbers, and a number. All of it wraps, at the 64 bits here or
/// earlier in a smaller type.
#[derive(Clone, Default)]
pub struct Sum<'db> {
    pub times: SmallVec<[(Origin<'db>, u64); 1]>,
    pub number: u64,
}

impl<'db> Sum<'db> {
    pub fn only(number: u64) -> Sum<'db> {
        Sum { times: SmallVec::new(), number }
    }

    pub fn of(value: Origin<'db>) -> Sum<'db> {
        Sum { times: smallvec![(value, 1)], number: 0 }
    }

    /// `self + other * by`.
    pub fn plus(mut self, other: &Sum<'db>, by: u64) -> Sum<'db> {
        for (value, times) in &other.times {
            match self.times.iter_mut().find(|(known, _)| known == value) {
                Some((_, known)) => *known = known.wrapping_add(times.wrapping_mul(by)),
                None => self.times.push((value.clone(), times.wrapping_mul(by))),
            }
        }
        self.times.retain(|(_, times)| *times != 0);
        self.number = self.number.wrapping_add(other.number.wrapping_mul(by));
        self
    }

    /// How far it is from `other`. `None`: that is not known here.
    pub fn distance_from(&self, other: &Sum<'db>) -> Option<i64> {
        let is_same: bool = self.times.len() == other.times.len() && self.times.iter().all(|one| other.times.contains(one));
        is_same.then_some(self.number.wrapping_sub(other.number) as i64)
    }

    /// Whether it can be worked out before the first step.
    pub fn is_known_at_start(&self) -> bool {
        self.times.iter().all(|((_, step), _)| *step == 0)
    }
}

/// What is known of a local.
struct Known<'db> {
    /// The last step that set it or a part of it.
    set_by: u32,
    sum: Sum<'db>,
}

/// What is known after some steps.
pub struct Sums<'a, 'db> {
    world: &'a World<'db>,
    about: &'a [About],
    locals: &'a [Local<'db>],
    known: FxHashMap<LocalId, Known<'db>>,
}

impl<'a, 'db> Sums<'a, 'db> {
    pub fn new(world: &'a World<'db>, about: &'a [About], locals: &'a [Local<'db>]) -> Sums<'a, 'db> {
        Sums { world, about, locals, known: FxHashMap::default() }
    }

    pub fn has_set(&self, local: LocalId) -> bool {
        self.known.contains_key(&local)
    }

    pub fn of_local(&self, local: LocalId) -> Sum<'db> {
        self.known.get(&local).map_or_else(|| Sum::of((Place::of(local), 0)), |known| known.sum.clone())
    }

    pub fn of(&self, operand: &Operand<'db>) -> Option<Sum<'db>> {
        let place: &Place<'db> = match operand {
            Operand::Constant(Constant::Bits { bits, .. }) => return Some(Sum::only(u64::try_from(*bits).ok()?)),
            Operand::Copy(place) | Operand::Move(place) => place,
            Operand::Constant(_) => return None,
        };
        let path: &[Part<'db>] = self.without_as(place)?;
        if self.about[place.local.0 as usize].is_borrowed || !path.iter().all(|part| matches!(part, Part::Field(_))) {
            return None;
        }
        let set_by = || self.known.get(&place.local).map_or(0, |known| known.set_by);
        Some(if path.is_empty() { self.of_local(place.local) } else { Sum::of((Place { local: place.local, path: path.iter().copied().collect() }, set_by())) })
    }

    /// The way to the place, without the types at its end that are other names
    /// for the same bytes: a `NonNull` as a pointer. `None`: for a part of
    /// them.
    fn without_as<'b>(&self, place: &'b Place<'db>) -> Option<&'b [Part<'db>]> {
        let mut path: &[Part<'db>] = &place.path;
        while let [before @ .., Part::As(ty)] = path {
            let whole: Ty<'db> = type_of_path(self.world, self.locals[place.local.0 as usize].ty, before)?;
            if self.size_bytes(whole)? != self.size_bytes(*ty)? {
                return None;
            }
            path = before;
        }
        Some(path)
    }

    fn size_bytes(&self, ty: Ty<'db>) -> Option<u64> {
        let layout = self.world.layout(ty).ok()?;
        layout.is_sized().then(|| layout.size_bytes())
    }

    fn of_value(&self, value: &Value<'db>, to: Ty<'db>) -> Option<Sum<'db>> {
        match value {
            Value::Use(from) => self.of(from),
            // `&*pointer` is `pointer`.
            Value::Address(place) if *place.path == [Part::Deref] => self.of_same_size(&Operand::Copy(Place::of(place.local)), to),
            Value::Cast { how: Cast::Pointer, from, .. } => self.of_same_size(from, to),
            Value::Aggregate { of: Aggregate::Adt { .. }, fields } if fields.len() == 1 => self.of_same_size(&fields[0], to),
            Value::Binary { op, left, right } if self.is_whole_number(left) => {
                let (left, right): (Sum<'db>, Sum<'db>) = (self.of(left)?, self.of(right)?);
                match op {
                    BinaryOp::Add | BinaryOp::AddWraps => Some(left.plus(&right, 1)),
                    BinaryOp::Sub | BinaryOp::SubWraps => Some(left.plus(&right, u64::MAX)),
                    BinaryOp::Mul | BinaryOp::MulWraps if right.times.is_empty() => Some(Sum::default().plus(&left, right.number)),
                    BinaryOp::Mul | BinaryOp::MulWraps if left.times.is_empty() => Some(Sum::default().plus(&right, left.number)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// A sum of `f64`s is not the sum of their bits.
    fn is_whole_number(&self, operand: &Operand<'db>) -> bool {
        type_of_operand(self.world, self.locals, operand).is_some_and(|ty| matches!(ty.kind(), TyKind::Int(_) | TyKind::Uint(_)))
    }

    /// The same bytes in another type.
    fn of_same_size(&self, from: &Operand<'db>, to: Ty<'db>) -> Option<Sum<'db>> {
        let from_ty: Ty<'db> = type_of_operand(self.world, self.locals, from)?;
        (self.size_bytes(from_ty)? == self.size_bytes(to)?).then(|| self.of(from))?
    }

    /// `pointer.offset(count)`, in bytes.
    fn of_offset(&self, call: &Call<'db>) -> Option<Sum<'db>> {
        let [pointer, count] = call.args.as_slice() else { return None };
        let item: Ty<'db> = type_of_operand(self.world, self.locals, pointer)?.builtin_deref(true)?;
        Some(self.of(pointer)?.plus(&self.of(count)?, self.size_bytes(item)?))
    }

    /// Notes what the step sets. `at`: its place among the steps.
    pub fn step(&mut self, step: &Step<'db>, at: usize) {
        let (to, sum): (&Place<'db>, Option<Sum<'db>>) = match &step.kind {
            StepKind::SetFlag { .. } => return,
            StepKind::Set { to, value } => (to, self.of_value(value, self.locals[to.local.0 as usize].ty)),
            StepKind::Intrinsic(call) => (&call.to, is_call_of(call, "offset").then(|| self.of_offset(call)).flatten()),
        };
        let sum: Option<Sum<'db>> = sum.filter(|_| to.path.is_empty());
        let set_by: u32 = at as u32 + 1;
        self.known.insert(to.local, Known { set_by, sum: sum.unwrap_or_else(|| Sum::of((Place::of(to.local), set_by))) });
    }
}
