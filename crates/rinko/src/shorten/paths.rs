//! Says the same place in fewer words: `array as [MaybeUninit<T>; 8]`, its
//! third item, that as a `T`, is the array's third item.
//!
//! Needed because `split` can't give a field its own local while the whole is
//! looked at as another type. Most such looks are at a type that only wraps the
//! first one.

use hir_def::EnumVariantId;
use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use super::types::next_type;
use crate::steps::*;
use crate::world::World;

/// How many types around each other are taken off.
const DEPTH_AT_MOST: usize = 8;

/// Whether anything is different now.
pub(super) fn simplify<'db>(world: &World<'db>, locals: &[Local<'db>], place: &mut Place<'db>) -> bool {
    if !place.path.iter().any(|part| matches!(part, Part::As(_))) {
        return false;
    }
    let mut way = Way { world, path: Vec::with_capacity(place.path.len()), types: vec![(locals[place.local.0 as usize].ty, None)] };
    for part in &place.path {
        if way.go(*part).is_none() {
            return false;
        }
    }
    let has_changed: bool = way.path != place.path.as_slice();
    if has_changed {
        place.path = way.path.into_iter().collect();
    }
    has_changed
}

struct Way<'a, 'db> {
    world: &'a World<'db>,
    path: Vec<Part<'db>>,
    /// The type before the first part, and after each one. With the variant
    /// that an enum is taken as.
    types: Vec<(Ty<'db>, Option<EnumVariantId>)>,
}

impl<'db> Way<'_, 'db> {
    fn here(&self) -> (Ty<'db>, Option<EnumVariantId>) {
        self.types[self.types.len() - 1]
    }

    fn push(&mut self, part: Part<'db>) -> Option<()> {
        let (ty, variant) = self.here();
        self.types.push(next_type(self.world, ty, variant, part)?);
        self.path.push(part);
        Some(())
    }

    /// Takes the last part back when it is a look at another type, and gives
    /// that type.
    fn take_look(&mut self) -> Option<Ty<'db>> {
        let Some(Part::As(ty)) = self.path.last().copied() else { return None };
        self.path.pop();
        self.types.pop();
        Some(ty)
    }

    fn size_of(&self, ty: Ty<'db>) -> Option<u64> {
        self.world.layout(ty).ok().filter(|of| of.is_sized()).map(|of| of.size_bytes())
    }

    /// `None`: a type on the way is not known.
    fn go(&mut self, part: Part<'db>) -> Option<()> {
        match part {
            Part::As(ty) => self.look(ty),
            Part::Field(field) if matches!(self.path.last(), Some(Part::As(_))) => {
                let (ty, _) = self.here();
                let of = self.world.layout(ty).ok()?;
                let (inner, _) = next_type(self.world, ty, None, part)?;
                // The type only wraps this field.
                if of.is_sized() && of.field_offset_bytes(field) == 0 && self.size_of(inner)? == of.size_bytes() {
                    self.take_look();
                    return self.look(inner);
                }
                self.push(part)
            }
            Part::Index(_) | Part::ConstantIndex { from_end: false, .. } => {
                if let (TyKind::Array(item, count), Some(before)) = (self.here().0.kind(), self.path.len().checked_sub(1))
                    && let (Part::As(_), TyKind::Array(own, own_count)) = (self.path[before], self.types[before].0.kind())
                    && count == own_count
                    && self.size_of(item)? == self.size_of(own)?
                {
                    self.take_look();
                    self.push(part)?;
                    return self.look(item);
                }
                self.push(part)
            }
            _ => self.push(part),
        }
    }

    /// The place as another type.
    fn look(&mut self, ty: Ty<'db>) -> Option<()> {
        while self.take_look().is_some() {}
        let (here, variant) = self.here();
        if here == ty && variant.is_none() {
            return Some(());
        }
        let size: u64 = self.size_of(ty)?;
        if variant.is_none() && self.goes_into(here, ty, size) {
            return Some(());
        }
        self.push(Part::As(ty))
    }

    /// Whether `ty` is inside of `from`, which only wraps it, or is its first
    /// item: goes there. Else goes to the first item that has its size.
    fn goes_into(&mut self, from: Ty<'db>, ty: Ty<'db>, size: u64) -> bool {
        let mut nearest: usize = self.path.len();
        let mut here: Ty<'db> = from;
        for _ in 0..DEPTH_AT_MOST {
            if here == ty {
                return true;
            }
            let Some(inner) = self.first_part(here, size) else { break };
            if self.push(inner).is_none() {
                break;
            }
            if matches!(inner, Part::ConstantIndex { .. }) {
                nearest = self.path.len();
            }
            here = self.here().0;
        }
        self.path.truncate(nearest);
        self.types.truncate(nearest + 1);
        false
    }

    /// The part at the start of a value that has `size` bytes, when it is the
    /// only one that can be meant.
    fn first_part(&self, of: Ty<'db>, size: u64) -> Option<Part<'db>> {
        let is_it = |ty: Ty<'db>| self.size_of(ty) == Some(size);
        match of.kind() {
            TyKind::Array(item, count) if size > 0 && is_it(item) && self.world.usize_of(count).is_ok_and(|count| count > 0) => Some(Part::ConstantIndex { offset: 0, from_end: false }),
            TyKind::Adt(adt, _) if adt.is_struct() && is_it(of) && size > 0 => {
                let layout = self.world.layout(of).ok()?;
                let field = (0..).map_while(|field| Some((field, self.world.field_type(of, None, field).ok()?))).find(|(_, ty)| is_it(*ty))?.0;
                (layout.field_offset_bytes(field) == 0).then_some(Part::Field(field))
            }
            _ => None,
        }
    }
}
