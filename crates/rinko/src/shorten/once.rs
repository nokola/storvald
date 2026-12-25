//! Looks through locals that only stand for something else: `*p` where `p` is
//! `&point` is `point`, and a copy of a value that never changes is that value.
//!
//! Needed because most of what a small function does is to take a reference
//! apart that its caller has just made. While `point` has an address it is in
//! memory, and no register can hold it.

use hir_ty::next_solver::{Ty, TyKind};
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::{IntoKind, Ty as _};

use super::locals::About;
use super::paths::simplify;
use super::types::{is_number, type_of_path, type_of_place};
use super::visit::{self, Access};
use crate::steps::*;
use crate::world::{Resolved, World};

/// What a local stands for, wherever it is read.
#[derive(Clone, Debug)]
enum Means<'db> {
    Constant(Constant<'db>),
    /// The value in a place that keeps it. `is_moved`: the local is the only
    /// one that reads it.
    Value { place: Place<'db>, is_moved: bool },
    /// The address of a place.
    Address(Place<'db>),
    /// The same with the length of the array that is there, or a table: `&array
    /// as &[T]`.
    Wide(Place<'db>),
}

struct Looker<'a, 'db> {
    world: &'a World<'db>,
    locals: &'a [Local<'db>],
    about: &'a [About],
    /// By `LocalId`.
    means: Vec<Option<Means<'db>>>,
    /// Come after `locals`.
    new_locals: Vec<Local<'db>>,
    has_changed: bool,
}

/// Whether anything is different now.
pub(super) fn look_through<'db>(world: &World<'db>, steps: &mut Steps<'db>, about: &[About]) -> bool {
    let locals: Vec<Local<'db>> = std::mem::take(&mut steps.locals);
    let mut look = Looker { world, locals: &locals, about, means: vec![None; locals.len()], new_locals: Vec::new(), has_changed: false };
    // `jumps::tidy` has put what sets a local before what reads it.
    for block in &mut steps.blocks {
        let mut at: usize = 0;
        while at < block.steps.len() {
            if let Some(kind) = look.step(&mut block.steps[at].kind) {
                block.steps.insert(at, Step { kind, ..block.steps[at].clone() });
                at += 1;
            }
            at += 1;
        }
        look.end(&mut block.end);
    }
    steps.cleanups.iter_mut().flat_map(|cleanup| &mut cleanup.parts).for_each(|part| look.operand(&mut part.value));
    let Looker { has_changed, new_locals, .. } = look;
    steps.locals = locals;
    steps.locals.extend(new_locals);
    has_changed
}

impl<'db> Looker<'_, 'db> {
    /// Returns a step to run before this one.
    fn step(&mut self, kind: &mut StepKind<'db>) -> Option<StepKind<'db>> {
        visit::operands_of_step(kind, &mut |operand| self.operand(operand));
        visit::places_of_step(kind, &mut |place, access| self.place(place, access));
        if let Some((to, value)) = self.answer(kind) {
            *kind = StepKind::Set { to, value };
            self.has_changed = true;
        }
        let (to, value): (&Place<'db>, &mut Value<'db>) = match kind {
            StepKind::Set { to, value } => (to, value),
            StepKind::Intrinsic(call) => {
                let meaning: Option<Means<'db>> = self.item_of(call);
                self.note(&call.to, meaning);
                return None;
            }
            StepKind::SetFlag { .. } => return None,
        };
        if let Value::Use(Operand::Copy(from) | Operand::Move(from)) = value
            && from.path.is_empty()
            && let Some(Means::Address(place)) = self.meaning_of(from)
            // `&*pointer` is only another name for `pointer`: `same` has put
            // one name in place of many.
            && *place.path != [Part::Deref]
        {
            *value = Value::Address(place.clone());
            self.has_changed = true;
        }
        let meaning: Option<Means<'db>> = self.meaning(to.local, value);
        self.note(to, meaning);
        let Value::Address(place) = value else { return None };
        let real: Place<'db> = self.behind_wide(place)?;
        let (address, make): (LocalId, StepKind<'db>) = self.address_of(real)?;
        *value = Value::Cast { how: Cast::Unsize, from: Operand::Move(Place::of(address)), to: self.type_of(to)? };
        self.has_changed = true;
        Some(make)
    }

    /// A new local with the address of `place`, and the step that sets it.
    fn address_of(&mut self, place: Place<'db>) -> Option<(LocalId, StepKind<'db>)> {
        let ty: Ty<'db> = Ty::new_ptr(self.world.interner(), self.type_of(&place)?, Mutability::Not);
        self.new_locals.push(Local { ty, name: None });
        let local = LocalId((self.locals.len() + self.new_locals.len() - 1) as u32);
        Some((local, StepKind::Set { to: Place::of(local), value: Value::Address(place) }))
    }

    fn note(&mut self, to: &Place<'db>, meaning: Option<Means<'db>>) {
        if to.path.is_empty() && self.about[to.local.0 as usize].has_one_value() && to.local != RETURNED {
            self.means[to.local.0 as usize] = meaning;
        }
    }

    /// How many items an array has that is asked for as a slice.
    fn answer(&self, kind: &StepKind<'db>) -> Option<(Place<'db>, Value<'db>)> {
        let (to, slice): (&Place<'db>, &Place<'db>) = match kind {
            StepKind::Set { to, value: Value::Len(place) } if *place.path == [Part::Deref] => (to, place),
            StepKind::Intrinsic(call) if is_call_of(call, "ptr_metadata") => match call.args.first()? {
                Operand::Copy(place) | Operand::Move(place) if place.path.is_empty() => (&call.to, place),
                _ => return None,
            },
            _ => return None,
        };
        let Means::Wide(at) = self.meaning_of(slice)? else { return None };
        let TyKind::Array(_, count) = self.type_of(at)?.kind() else { return None };
        let (count, usize): (u64, Ty<'db>) = (self.world.usize_of(count).ok()?, self.world.interner().default_types().types.usize);
        Some((to.clone(), Value::Use(Operand::Constant(Constant::Bits { bits: u128::from(count), ty: usize }))))
    }

    /// The item of an array that a call gives the address of.
    fn item_of(&self, call: &Call<'db>) -> Option<Means<'db>> {
        if is_call_of(call, "slice_get_unchecked") {
            let [Operand::Copy(slice) | Operand::Move(slice), Operand::Constant(Constant::Bits { bits: index, .. })] = call.args.as_slice() else { return None };
            let Means::Wide(array) = self.meaning_of(slice).filter(|_| slice.path.is_empty())? else { return None };
            let TyKind::Array(_, length) = self.type_of(array)?.kind() else { return None };
            let offset: u64 = u64::try_from(*index).ok()?;
            return (offset < self.world.usize_of(length).ok()?).then(|| Means::Address(array.then(Part::ConstantIndex { offset, from_end: false })));
        }
        self.moved_pointer(call)
    }

    /// The item of an array that so many items after another one is.
    fn moved_pointer(&self, call: &Call<'db>) -> Option<Means<'db>> {
        if !is_call_of(call, "offset") && !is_call_of(call, "arith_offset") {
            return None;
        }
        let [Operand::Copy(from) | Operand::Move(from), Operand::Constant(Constant::Bits { bits: count, .. })] = call.args.as_slice() else { return None };
        let Means::Address(at) = self.meaning_of(from).filter(|_| from.path.is_empty())? else { return None };
        // The item may be looked at as another type.
        let mut path = at.path.clone();
        let look: Option<Part<'db>> = if matches!(path.last(), Some(Part::As(_))) { path.pop() } else { None };
        let Some(Part::ConstantIndex { offset, from_end: false }) = path.pop() else { return None };
        let array: Place<'db> = Place { local: at.local, path };
        let TyKind::Array(item, length) = self.type_of(&array)?.kind() else { return None };
        let pointed: Ty<'db> = self.locals[from.local.0 as usize].ty.builtin_deref(true)?;
        let is_whole_item: bool = self.world.layout(pointed).ok()?.size_bytes() == self.world.layout(item).ok()?.size_bytes();
        let offset: u64 = offset.checked_add(u64::try_from(*count).ok()?)?;
        if !is_whole_item || offset >= self.world.usize_of(length).ok()? {
            return None;
        }
        let mut item: Place<'db> = array.then(Part::ConstantIndex { offset, from_end: false });
        item.path.extend(look);
        Some(Means::Address(item))
    }

    fn type_of(&self, place: &Place<'db>) -> Option<Ty<'db>> {
        type_of_place(self.world, self.locals, place)
    }

    fn end(&mut self, end: &mut End<'db>) {
        visit::operands_of_end(end, &mut |operand| self.operand(operand));
        visit::places_of_end(end, &mut |place, access| self.place(place, access));
    }

    fn meaning_of(&self, place: &Place<'db>) -> Option<&Means<'db>> {
        self.means[place.local.0 as usize].as_ref()
    }

    fn meaning(&self, to: LocalId, value: &Value<'db>) -> Option<Means<'db>> {
        let is_same_type = |place: &Place<'db>| type_of_place(self.world, self.locals, place) == Some(self.locals[to.0 as usize].ty);
        match value {
            Value::Use(Operand::Constant(constant @ Constant::Bits { ty, .. })) if is_number(*ty) => Some(Means::Constant(constant.clone())),
            Value::Use(Operand::Constant(constant @ Constant::NoBytes(_))) => Some(Means::Constant(constant.clone())),
            Value::Use(from @ (Operand::Copy(place) | Operand::Move(place))) if self.is_lasting(place) && visit::is_in_local(place) && is_same_type(place) => {
                let is_moved: bool = matches!(from, Operand::Move(_)) && place.path.is_empty() && self.about[place.local.0 as usize].reads == 1;
                Some(Means::Value { place: place.clone(), is_moved })
            }
            Value::Address(place) => match self.behind_wide(place) {
                Some(at) => Some(Means::Wide(at)),
                None => self.has_lasting_address(place).then(|| Means::Address(place.clone())),
            },
            Value::Cast { how: Cast::Pointer, from: Operand::Copy(from) | Operand::Move(from), to } if from.path.is_empty() => self.cast_pointer(from, *to),
            Value::Cast { how: Cast::Unsize, from: Operand::Copy(from) | Operand::Move(from), to } if from.path.is_empty() && to.builtin_deref(true).is_some() => self.behind(from).map(Means::Wide),
            _ => None,
        }
    }

    /// Whether the way to the place leads only through values that stay as
    /// they are. What is behind an address can change, but not where it is.
    fn is_lasting(&self, place: &Place<'db>) -> bool {
        let deref_count: usize = place.path.iter().filter(|part| **part == Part::Deref).count();
        self.about[place.local.0 as usize].keeps_its_value() && deref_count <= 1 && visit::indexes_in(place).next().is_none()
    }

    fn has_lasting_address(&self, place: &Place<'db>) -> bool {
        match visit::is_in_local(place) {
            // A check of an index stays where it is.
            true => visit::indexes_in(place).next().is_none(),
            false => self.is_lasting(place),
        }
    }

    /// What a reference or a raw pointer in a local points at.
    fn behind(&self, pointer: &Place<'db>) -> Option<Place<'db>> {
        self.locals[pointer.local.0 as usize].ty.builtin_deref(true)?;
        match self.meaning_of(pointer) {
            Some(Means::Address(place)) => Some(place.clone()),
            Some(Means::Wide(_)) => None,
            _ => self.about[pointer.local.0 as usize].has_one_value().then(|| pointer.then(Part::Deref)),
        }
    }

    /// The place itself, for one behind a pointer to a slice that is really an
    /// array. `None`: it is no such place, or one of the array's items.
    fn behind_wide(&self, place: &Place<'db>) -> Option<Place<'db>> {
        let Means::Wide(at) = self.meaning_of(place)? else { return None };
        let real: Place<'db> = with_path(at, place.path.strip_prefix(&[Part::Deref])?);
        (self.type_of(&real)? != self.type_of(place)?).then_some(real)
    }

    /// `&point as *const Point as *const u8`: the same address, and what is
    /// there as another type, when it has no more bytes.
    fn cast_pointer(&self, from: &Place<'db>, to: Ty<'db>) -> Option<Means<'db>> {
        let to_ty: Ty<'db> = to.builtin_deref(true)?;
        let from_ty: Ty<'db> = self.locals[from.local.0 as usize].ty.builtin_deref(true)?;
        let (behind, from_ty): (Place<'db>, Ty<'db>) = match self.meaning_of(from) {
            Some(Means::Wide(at)) if from_ty == to_ty => return Some(Means::Wide(at.clone())),
            Some(Means::Wide(at)) => (at.clone(), self.type_of(at)?),
            _ => (self.behind(from)?, from_ty),
        };
        if from_ty == to_ty {
            return Some(Means::Address(behind));
        }
        let (from, to) = (self.world.layout(from_ty).ok()?, self.world.layout(to_ty).ok()?);
        if !from.is_sized() || !to.is_sized() || to.size_bytes() > from.size_bytes() {
            return None;
        }
        let mut at: Place<'db> = behind.then(Part::As(to_ty));
        simplify(self.world, self.locals, &mut at);
        Some(Means::Address(at))
    }

    fn operand(&mut self, operand: &mut Operand<'db>) {
        let (Operand::Copy(place) | Operand::Move(place)) = &*operand else { return };
        if !place.path.is_empty() {
            return;
        }
        let is_moved: bool = matches!(operand, Operand::Move(_));
        let reads: u32 = self.about[place.local.0 as usize].reads;
        let new: Operand<'db> = match self.meaning_of(place) {
            Some(Means::Constant(constant)) => Operand::Constant(constant.clone()),
            // A function that gets a moved value may write over it. A copy in a
            // loop leaves its source for the next time.
            Some(Means::Value { place, is_moved: true }) if is_moved && reads == 1 => Operand::Move(place.clone()),
            Some(Means::Value { place, .. }) => Operand::Copy(place.clone()),
            _ => return,
        };
        *operand = new;
        self.has_changed = true;
    }

    fn place(&mut self, place: &mut Place<'db>, access: Access) {
        self.indexes(place);
        // The local itself is written, or is what the operand's value is.
        if place.path.is_empty() || access == Access::AtPanic {
            return;
        }
        let new: Option<Place<'db>> = match self.meaning_of(place) {
            Some(Means::Address(at)) if place.path[0] == Part::Deref => Some(with_path(at, &place.path[1..])),
            // Up to where the slice itself is meant. Its items are the array's.
            Some(Means::Wide(at)) if place.path[0] == Part::Deref && place.path.len() > 1 => {
                let real: Place<'db> = with_path(at, &place.path[1..]);
                (self.type_of(&real).is_some() && self.type_of(&real) == self.type_of(place)).then_some(real)
            }
            Some(Means::Value { place: from, .. }) => Some(with_path(from, &place.path)),
            _ => None,
        };
        if let Some(new) = new {
            *place = new;
            self.has_changed = true;
        }
        self.has_changed |= simplify(self.world, self.locals, place);
    }

    fn indexes(&mut self, place: &mut Place<'db>) {
        if visit::indexes_in(place).next().is_none() {
            return;
        }
        let number_of = |local: LocalId| match &self.means[local.0 as usize] {
            Some(Means::Constant(Constant::Bits { bits, .. })) => Some(*bits),
            _ => None,
        };
        self.has_changed |= index_by_number(self.world, self.locals, place, number_of);
        for part in &mut place.path {
            if let Part::Index(index) = part
                && let Some(Means::Value { place: from, .. }) = &self.means[index.0 as usize]
                && from.path.is_empty()
            {
                *index = from.local;
                self.has_changed = true;
            }
        }
    }
}

/// Writes a known index of an array into the place itself. One that is in
/// bounds needs no check. Whether anything is different now.
pub(super) fn index_by_number<'db>(world: &World<'db>, locals: &[Local<'db>], place: &mut Place<'db>, number_of: impl Fn(LocalId) -> Option<u128>) -> bool {
    let mut has_changed: bool = false;
    for at in 0..place.path.len() {
        let Part::Index(index) = place.path[at] else { continue };
        let Some(number) = number_of(index) else { continue };
        let Some(TyKind::Array(_, count)) = type_of_path(world, locals[place.local.0 as usize].ty, &place.path[..at]).map(|ty| ty.kind()) else { continue };
        if world.usize_of(count).is_ok_and(|count| number < u128::from(count)) {
            place.path[at] = Part::ConstantIndex { offset: number as u64, from_end: false };
            has_changed = true;
        }
    }
    has_changed
}

pub(super) fn is_call_of(call: &Call<'_>, wanted: &str) -> bool {
    matches!(&call.what, Callee::Known(resolved) if matches!(&**resolved, Resolved::Intrinsic { name, .. } if name == wanted))
}

fn with_path<'db>(start: &Place<'db>, path: &[Part<'db>]) -> Place<'db> {
    let mut place: Place<'db> = start.clone();
    place.path.extend(path.iter().copied());
    place
}
