//! What a panic has to drop at each call, for the player's `cleanup`: which
//! values, and where in the frame they are.
//!
//! The function's own code has no part for a panic. That keeps it short, but a
//! value to drop then has to be in memory whenever such a call is made. One
//! whose parts are in registers is written there right before the call.

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{DebugTag, Inst, InstBuilder, StackSlot, Type, Value, types};
use hir_def::EnumVariantId;
use hir_ty::next_solver::{Ty, TyKind};
use rinko_player::name::Name;
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::IntoKind;

use super::held::Held;
use super::maker::{Done, Maker};
use super::pointer::Pointer;
use super::shape::Shape;
use super::spot::Spot;
use crate::steps::{Cleanup, CleanupId, CleanupPart, CleanupWhat, FlagId, LocalId, Part, Place};
use crate::world::{Instance, TypeLayout, What};

#[derive(Default)]
pub(crate) struct Cleanups<'db> {
    /// By `CleanupId`. `None`: nobody notices when it is not dropped.
    values: Vec<Option<ToDrop<'db>>>,
    /// By `CleanupId`: the first of `drops` from there on, once a call needed
    /// it.
    first_drops: FxHashMap<CleanupId, Option<u32>>,
    /// The locals and flags in `values`, with where they are.
    pub locals: FxHashMap<LocalId, Home>,
    pub flags: FxHashMap<FlagId, StackSlot>,
    /// What the calls so far need.
    pub drops: Vec<DropInFrame>,
    /// Of the step whose code is made now.
    pub first_drop: Option<u32>,
    /// The same: those with something to write to memory before the panic.
    to_write: Vec<CleanupId>,
    /// By `CleanupId`, of those that ask for a variant: whether it is to be
    /// dropped.
    answers: FxHashMap<CleanupId, StackSlot>,
}

#[derive(Clone, Copy)]
struct ToDrop<'db> {
    ty: Ty<'db>,
    local: LocalId,
    /// The local has the address of what the offset counts from.
    is_behind: bool,
    offset_bytes: u64,
}

/// Where a local is, for the whole function.
#[derive(Clone, Copy, Default)]
pub(crate) enum Home {
    /// It has no bytes.
    #[default]
    Nowhere,
    In(StackSlot),
    /// The slot has the local's address.
    Behind(StackSlot),
}

/// A `message::DropAtPanic` while it is not known where the slots go.
pub(crate) struct DropInFrame {
    pub at: Option<(StackSlot, i32)>,
    pub behind: Option<u32>,
    pub extra_at: Option<(StackSlot, i32)>,
    pub flag: Option<StackSlot>,
    pub function: Name,
    pub then: Option<u32>,
}

impl<'db> Maker<'_, 'db> {
    /// Finds what is to be dropped, and which locals that keeps in memory.
    pub fn find_cleanups(&mut self, layouts: &[TypeLayout<'db>], in_memory: &mut [bool]) -> Done<()> {
        for cleanup in &self.steps.cleanups {
            let value: Option<ToDrop<'db>> = self.value_to_drop(cleanup, layouts)?;
            if value.is_some() && cleanup.asks_variant {
                let slot: StackSlot = self.small_slot(1);
                self.cleanups.answers.insert(CleanupId(self.cleanups.values.len() as u32), slot);
            }
            if let Some(value) = value {
                in_memory[value.local.0 as usize] = true;
                self.cleanups.locals.insert(value.local, Home::Nowhere);
                if let Some(flag) = cleanup.flag {
                    let slot: StackSlot = self.small_slot(1);
                    self.cleanups.flags.entry(flag).or_insert(slot);
                }
            }
            self.cleanups.values.push(value);
        }
        Ok(())
    }

    fn value_to_drop(&mut self, cleanup: &Cleanup<'db>, layouts: &[TypeLayout<'db>]) -> Done<Option<ToDrop<'db>>> {
        let Cleanup { place, .. } = cleanup;
        let (is_behind, path) = match place.path.split_first() {
            Some((Part::Deref, path)) => (true, path),
            _ => (false, place.path.as_slice()),
        };
        let mut of: TypeLayout<'db> = layouts[place.local.0 as usize].clone();
        if is_behind {
            let to: Ty<'db> = of.ty.builtin_deref(true).ok_or_else(|| self.refuse_type("a drop behind a value", &of))?;
            of = self.world.layout(to)?;
        }
        let mut align_bytes: u64 = of.align_bytes();
        let mut offset_bytes: u64 = 0;
        let mut variant: Option<EnumVariantId> = None;
        for part in path {
            match part {
                Part::Field(field) => {
                    offset_bytes += of.field_offset_bytes(*field);
                    of = self.world.field(&of, variant.take(), *field)?;
                }
                Part::Variant(id) => {
                    of = self.world.variant_layout(&of, *id);
                    variant = Some(*id);
                }
                Part::As(ty) => of = self.layout(*ty)?,
                Part::ConstantIndex { offset, from_end: false } if let TyKind::Array(item, _) = of.ty.kind() => {
                    of = self.world.layout(item)?;
                    offset_bytes += offset * of.size_bytes();
                }
                Part::Subslice { from, to, from_end: false } if let TyKind::Array(item, _) = of.ty.kind() => {
                    offset_bytes += u64::from(*from) * self.world.layout(item)?.size_bytes();
                    of = self.world.layout(Ty::new_array(self.world.interner(), item, u64::from(to - from)))?;
                }
                _ => return Err(self.refuse(format!("a drop at a panic of a part like {part:?}"))),
            }
            align_bytes = align_bytes.min(of.align_bytes());
        }
        if cleanup.what == CleanupWhat::PutInPlace {
            return Ok(Some(ToDrop { ty: self.world.field_type(of.ty, None, 1)?, local: place.local, is_behind, offset_bytes }));
        }
        // A field of a `packed` struct can't be dropped where it is.
        let is_misplaced: bool = align_bytes < of.align_bytes();
        let is_dyn: bool = matches!(of.ty.kind(), TyKind::Dynamic(..));
        Ok((!is_misplaced && !is_dyn && self.world.has_effect_when_dropped(of.ty)).then_some(ToDrop { ty: of.ty, local: place.local, is_behind, offset_bytes }))
    }

    /// Notes where the locals are. Goes into the entry block.
    pub fn settle_cleanups(&mut self) -> Done<()> {
        let locals: Vec<LocalId> = self.cleanups.locals.keys().copied().collect();
        for id in locals {
            let spot = self.local(id);
            let at: Pointer = spot.pointer().ok_or_else(|| self.refuse_type("a drop at a panic of a value in registers", &spot.of))?;
            let home: Home = match at.slot() {
                _ if at.is_nowhere() => Home::Nowhere,
                Some(slot) => Home::In(slot),
                None => {
                    let slot: StackSlot = self.small_slot(8);
                    let address = at.address(self);
                    Pointer::stack(slot).store(self, address);
                    Home::Behind(slot)
                }
            };
            self.cleanups.locals.insert(id, home);
        }
        Ok(())
    }

    /// From here on calls name `cleanup` for a panic.
    pub fn at_panic(&mut self, cleanup: Option<CleanupId>) -> Done<()> {
        self.cleanups.to_write.clear();
        let mut next: Option<CleanupId> = cleanup;
        while let Some(id) = next {
            let cleanup: &Cleanup<'db> = &self.steps.cleanups[id.0 as usize];
            if (cleanup.asks_variant || !cleanup.parts.is_empty()) && self.cleanups.values[id.0 as usize].is_some() {
                self.cleanups.to_write.push(id);
            }
            next = cleanup.then;
        }
        // First the last one: each drop leads to one that is there already.
        let mut new: Vec<CleanupId> = Vec::new();
        let mut next: Option<CleanupId> = cleanup;
        let mut first: Option<u32> = None;
        while let Some(id) = next {
            if let Some(known) = self.cleanups.first_drops.get(&id) {
                first = *known;
                break;
            }
            new.push(id);
            next = self.steps.cleanups[id.0 as usize].then;
        }
        for id in new.into_iter().rev() {
            if let Some(value) = self.cleanups.values[id.0 as usize] {
                let mut drop: DropInFrame = self.drop_in_frame(&self.steps.cleanups[id.0 as usize], value, first)?;
                drop.flag = self.cleanups.answers.get(&id).copied().or(drop.flag);
                self.cleanups.drops.push(drop);
                first = Some(self.cleanups.drops.len() as u32 - 1);
            }
            self.cleanups.first_drops.insert(id, first);
        }
        self.cleanups.first_drop = first;
        Ok(())
    }

    fn drop_in_frame(&mut self, cleanup: &Cleanup<'db>, value: ToDrop<'db>, then: Option<u32>) -> Done<DropInFrame> {
        let ToDrop { ty, local, is_behind, offset_bytes } = value;
        let offset: u32 = u32::try_from(offset_bytes).ok().filter(|offset| *offset <= i32::MAX as u32).ok_or_else(|| self.refuse("a drop at a panic so far behind an address"))?;
        let (at, behind) = match self.cleanups.locals[&local] {
            Home::Nowhere => (None, None),
            Home::In(slot) if is_behind => (Some((slot, 0)), Some(offset)),
            Home::In(slot) => (Some((slot, offset as i32)), None),
            Home::Behind(slot) if !is_behind => (Some((slot, 0)), Some(offset)),
            Home::Behind(_) => return Err(self.refuse("a drop at a panic behind two addresses")),
        };
        let is_wide: bool = is_behind && matches!(self.shape(&self.local(local).of), Shape::Two(..));
        let extra_at = at.filter(|_| is_wide).map(|(slot, _)| (slot, self.target.pointer.bytes() as i32));
        let instance: Instance<'db> = Instance::whole(match cleanup.what {
            CleanupWhat::Drop => What::Drop(ty),
            CleanupWhat::DropParts => What::DropParts(ty),
            CleanupWhat::PutInPlace => What::PutInPlace(ty),
        });
        self.links.need(instance);
        let flag: Option<StackSlot> = cleanup.flag.map(|flag| self.cleanups.flags[&flag]);
        Ok(DropInFrame { at, behind, extra_at, flag, function: self.world.name(&instance), then })
    }

    /// Writes to memory what a panic drops, where that is in registers. Goes
    /// before each call that a panic can come out of.
    pub fn put_cleanups_together(&mut self) -> Done<()> {
        for id in self.cleanups.to_write.clone() {
            let cleanup: &Cleanup<'db> = &self.steps.cleanups[id.0 as usize];
            if let Some(&answer) = self.cleanups.answers.get(&id) {
                self.write_answer(cleanup, answer)?;
            }
            for CleanupPart { path, value } in &cleanup.parts {
                let to: Spot<'db> = self.spot(&Place { local: cleanup.place.local, path: path.clone() })?;
                let held: Held<'db> = self.operand(value)?;
                self.store(&to, &held)?;
            }
        }
        Ok(())
    }

    /// Writes whether every enum on the way to the place holds the variant that
    /// the place is in.
    fn write_answer(&mut self, cleanup: &Cleanup<'db>, to: StackSlot) -> Done<()> {
        let mut answer: Value = match cleanup.flag {
            Some(flag) => Pointer::stack(self.cleanups.flags[&flag]).load(self, types::I8),
            None => self.bcx.ins().iconst(types::I8, 1),
        };
        let Place { local, path } = &cleanup.place;
        for (at, part) in path.iter().enumerate() {
            let Part::Variant(variant) = part else { continue };
            let of: Spot<'db> = self.spot(&Place { local: *local, path: path[..at].iter().copied().collect() })?;
            let held: Held<'db> = self.read(&of);
            let number: Held<'db> = self.discriminant_of(&held)?;
            let number: Value = self.one(&number)?;
            let ty: Type = self.type_of(number);
            let wanted: Value = self.int(ty, self.world.discriminant(*variant)? as u128);
            let is_it: Value = self.bcx.ins().icmp(IntCC::Equal, number, wanted);
            answer = self.bcx.ins().band(answer, is_it);
        }
        Pointer::stack(to).store(self, answer);
        Ok(())
    }

    /// Notes for a call that a panic can come out of what is to be dropped
    /// then.
    pub fn may_panic(&mut self, call: Inst) {
        if let Some(first) = self.cleanups.first_drop {
            self.bcx.func.debug_tags.set(call, [DebugTag::User(first)]);
        }
    }
}
