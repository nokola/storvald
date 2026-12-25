//! Looks for mistakes in finished steps: a value used after it moved, one that
//! nobody dropped, a local read before it was set.
//!
//! Needed because such a mistake makes no wrong picture and no error: it is a
//! crash, much later and somewhere else. Knows nothing of how the steps were
//! made, so that it can't repeat a mistake of theirs.

use std::fmt::Write as _;

use base_db::Crate;
use hir_def::{AdtId, HasModule as _, VariantId};
use hir_ty::InferBodyId;
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::infer::DbInternerInferExt;
use hir_ty::next_solver::{DbInterner, Ty, TyKind, TypingMode};
use rustc_type_ir::inherent::IntoKind;

use super::cleanups;
use super::types::Types;
use crate::steps::visit::{for_each_operand, for_each_target};
use crate::steps::*;

/// Everything wrong with a body's steps, each in one line. Empty: nothing.
///
/// `is_constant`: of a constant or a static, which never drops what it makes.
pub fn check<'db>(db: &'db dyn HirDatabase, owner: InferBodyId<'db>, built: &Built<'db>, is_constant: bool) -> Vec<String> {
    let krate: Crate = owner.krate(db);
    let interner: DbInterner<'db> = DbInterner::new_with(db, krate);
    let infcx = interner.infer_ctxt().build(TypingMode::non_body_analysis());
    let types = Types::new(db, krate, infcx, db.trait_environment(owner.generic_def(db)));
    let mut faults: Vec<String> = Vec::new();
    let mut all: Vec<(&Steps<'db>, bool)> = vec![(&built.steps, is_constant)];
    all.extend(built.promoted.iter().map(|steps| (steps, true)));
    all.extend(built.coroutine.iter().map(|coroutine| (&coroutine.at_drop, false)));
    for (steps, is_constant) in all {
        let mut checker = Checker { types: &types, steps, is_constant, taken_apart: taken_apart(steps), faults: Vec::new() };
        checker.run();
        faults.append(&mut checker.faults);
    }
    faults.sort();
    faults.dedup();
    faults
}

struct Checker<'a, 'db> {
    types: &'a Types<'db>,
    steps: &'a Steps<'db>,
    is_constant: bool,
    /// By local: something moves out of a variant of this enum. What is left of
    /// it then stays behind at a panic.
    taken_apart: Vec<bool>,
    faults: Vec<String>,
}

/// What is known at one point.
#[derive(Clone, PartialEq, Eq, Default)]
struct Known<'db> {
    /// By local: it was set on every way here.
    is_set: Vec<bool>,
    /// By local: it was set on some way here, and has something to drop.
    may_hold: Vec<bool>,
    /// Places that moved or were dropped on some way here. With the block it
    /// happened in.
    gone: Vec<(Place<'db>, u32)>,
    /// Enums that hold a variant with nothing to drop, on some way here.
    empty: Vec<Place<'db>>,
    /// The place whose old value was dropped right before: `list[at] = new`
    /// can't panic any more after that.
    dropped: Option<Place<'db>>,
}

impl<'db> Checker<'_, 'db> {
    fn run(&mut self) {
        let count: usize = self.steps.blocks.len();
        for block in &self.steps.blocks {
            let mut is_outside: bool = false;
            for_each_target(&block.end, |to| is_outside |= to.0 as usize >= count);
            if is_outside {
                self.faults.push("goes on in a block that does not exist".to_owned());
                return;
            }
        }
        let locals: usize = self.steps.locals.len();
        let mut start = Known { is_set: vec![false; locals], may_hold: vec![false; locals], ..Known::default() };
        for param in 1..=self.steps.param_count {
            start.is_set[param] = true;
            start.may_hold[param] = self.types.needs_drop(self.steps.locals[param].ty);
        }
        let mut at_start: Vec<Option<Known<'db>>> = vec![None; count];
        at_start[START.0 as usize] = Some(start);
        let mut waiting: Vec<u32> = vec![START.0];
        while let Some(block) = waiting.pop() {
            let mut known: Known<'db> = at_start[block as usize].clone().expect("a way leads here");
            self.pass(block, &mut known);
            let steps: &Steps<'db> = self.steps;
            let mut way: usize = 0;
            for_each_target(&steps.blocks[block as usize].end, |to| {
                let mut known: Known<'db> = known.clone();
                self.learn_variant(&steps.blocks[block as usize], way, &mut known);
                way += 1;
                let is_new: bool = match &mut at_start[to.0 as usize] {
                    Some(before) => before.join(&known),
                    none => {
                        *none = Some(known);
                        true
                    }
                };
                if is_new && !waiting.contains(&to.0) {
                    waiting.push(to.0);
                }
            });
        }
    }

    /// Adds what the `way`th way on from a block tells that looks at which
    /// variant an enum holds: nothing of the other variants is there.
    fn learn_variant(&self, block: &Block<'db>, way: usize, known: &mut Known<'db>) -> Option<()> {
        let End::Switch { targets, .. } = &block.end else { return None };
        let StepKind::Set { value: Value::Discriminant(place), .. } = &block.steps.last()?.kind else { return None };
        let ty: Ty<'db> = self.types.normalize(self.types.place(&self.steps.locals, place)?);
        let TyKind::Adt(def, _) = ty.kind() else { return None };
        let AdtId::EnumId(id) = def.def_id() else { return None };
        let number_ty: Ty<'db> = self.types.discriminant(id.into());
        let mut needs_drop: bool = false;
        for &(variant, _) in id.enum_variants(self.types.db).variants.values() {
            let number: u128 = self.types.variant_number(variant, number_ty)?;
            let is_listed: bool = targets.iter().any(|&(bits, _)| bits == number);
            if targets.get(way).map_or(!is_listed, |&(bits, _)| bits == number) {
                let count = VariantId::from(variant).fields(self.types.db).len() as u32;
                let mut fields = (0..count).filter_map(|field| self.types.field(ty, Some(variant), field));
                needs_drop |= fields.any(|field| self.types.needs_drop(field));
            } else {
                known.gone.retain(|(gone, _)| !is_part_of(gone, &place.then(Part::Variant(variant))));
            }
        }
        if !needs_drop {
            known.empty.push(place.clone());
        }
        Some(())
    }

    fn pass(&mut self, block: u32, known: &mut Known<'db>) {
        let Block { steps, end, end_at_panic, .. } = &self.steps.blocks[block as usize];
        for step in steps {
            let StepKind::Set { to, value } = &step.kind else { continue };
            let is_checked: bool = known.dropped.take().as_ref() == Some(to);
            if !is_checked && cleanups::can_step_panic(&mut step.kind.clone()) {
                self.at_panic(step.at_panic, known);
            }
            for_each_operand(value, &mut |operand| self.operand(operand, block, known));
            match value {
                Value::Address(place) | Value::Len(place) => self.read(place, "its address was taken", known),
                Value::Discriminant(place) => self.is_set(place, known),
                _ => {}
            }
            self.set(to, known);
        }
        match end {
            End::Switch { value, .. } => self.operand(value, block, known),
            End::Call(Call { what, args, to, then }) => {
                if let Callee::Pointer(pointer) = what {
                    self.operand(pointer, block, known);
                }
                for arg in args {
                    self.operand(arg, block, known);
                }
                self.at_panic(*end_at_panic, known);
                if then.is_some() {
                    self.set(to, known);
                }
            }
            End::Drop { place, what, flag, .. } => {
                if flag.is_none() {
                    match what {
                        DropWhat::All => self.drop_all(place, known),
                        DropWhat::BoxMemory => self.is_set(place, known),
                    }
                }
                let puts_new: bool = end_at_panic.is_some_and(|first| self.steps.cleanups[first.0 as usize].what == CleanupWhat::PutInPlace);
                if puts_new {
                    self.at_panic(*end_at_panic, known);
                }
                known.lose(place, block);
                if !puts_new {
                    self.at_panic(*end_at_panic, known);
                }
                known.dropped = Some(place.clone());
            }
            End::Return => self.at_return(known),
            End::Goto(_) | End::Unreachable { .. } | End::Refused(_) => {}
        }
    }

    /// A panic here drops what is there: no more, and nothing twice. And no
    /// less, where someone could tell.
    fn at_panic(&mut self, first: Option<CleanupId>, known: &Known<'db>) {
        let mut listed: Vec<LocalId> = Vec::new();
        let mut next: Option<CleanupId> = first;
        while let Some(id) = next {
            let Cleanup { place, flag, asks_variant, parts, then, .. } = &self.steps.cleanups[id.0 as usize];
            if flag.is_none() && !asks_variant && parts.is_empty() {
                self.drop_all(place, known);
            }
            listed.push(place.local);
            for part in parts {
                if let Operand::Copy(value) | Operand::Move(value) = &part.value {
                    self.is_set(value, known);
                    listed.push(value.local);
                }
            }
            next = *then;
        }
        for (index, &may_hold) in known.may_hold.iter().enumerate().skip(1) {
            let local = LocalId(index as u32);
            let mut touched = known.gone.iter().map(|(gone, _)| gone).chain(&known.empty);
            let is_left: bool = may_hold
                && known.is_set[index]
                && !self.taken_apart[index]
                && self.types.has_effect_when_dropped(self.steps.local(local).ty)
                && !listed.contains(&local)
                && !touched.any(|place| place.local == local);
            if is_left {
                let place: String = self.text(&Place::of(local));
                self.faults.push(format!("{place}: a panic leaves it behind"));
            }
        }
    }

    fn operand(&mut self, operand: &Operand<'db>, block: u32, known: &mut Known<'db>) {
        match operand {
            Operand::Copy(place) => self.read(place, "it was read", known),
            Operand::Move(place) => {
                self.read(place, "it was moved", known);
                known.lose(place, block);
            }
            Operand::Constant(_) => {}
        }
    }

    /// A value has to be all there: neither moved before, nor any part of it.
    fn read(&mut self, place: &Place<'db>, what: &str, known: &Known<'db>) {
        self.is_set(place, known);
        if let Some((gone, block)) = known.gone.iter().find(|(gone, _)| overlap(gone, place)) {
            let text: String = self.text(place);
            let gone: String = self.text(gone);
            self.faults.push(format!("{text}: {what} after {gone} had moved (b{block})"));
        }
    }

    /// As `read`, but a part that has no drop of its own may have moved.
    fn drop_all(&mut self, place: &Place<'db>, known: &Known<'db>) {
        let mut known: Known<'db> = known.clone();
        known.gone.retain(|(gone, _)| {
            self.types.place(&self.steps.locals, gone).is_none_or(|ty| self.types.needs_drop(ty))
        });
        self.read(place, "it was dropped", &known);
    }

    fn is_set(&mut self, place: &Place<'db>, known: &Known<'db>) {
        if self.types.place(&self.steps.locals, place).is_none() {
            self.faults.push(format!("{}: no such place in its type", self.text(place)));
        }
        for local in locals_of(place) {
            if !known.is_set[local.0 as usize] && !self.has_no_bytes(self.steps.local(local).ty) {
                self.faults.push(format!("{}: used before it was set", self.text(place)));
            }
        }
    }

    /// Something in the place now is lost without its drop.
    fn set(&mut self, to: &Place<'db>, known: &mut Known<'db>) {
        if !to.path.is_empty() {
            self.is_set(to, known);
        }
        known.gone.retain(|(gone, _)| !is_part_of(gone, to));
        known.empty.retain(|empty| !is_part_of(empty, to));
        if to.path.is_empty() {
            let local: usize = to.local.0 as usize;
            known.is_set[local] = true;
            known.may_hold[local] = self.types.needs_drop(self.steps.locals[local].ty);
        }
    }

    /// Everything but what is given back has moved or was dropped.
    fn at_return(&mut self, known: &Known<'db>) {
        if !known.is_set[0] && !self.has_no_bytes(self.steps.locals[0].ty) && !self.is_reserved() {
            self.faults.push("returns before its value was set".to_owned());
        }
        if let Some((gone, block)) = known.gone.iter().find(|(gone, _)| gone.local == RETURNED) {
            let gone: String = self.text(gone);
            self.faults.push(format!("{gone}: returned after it had moved (b{block})"));
        }
        if self.is_constant {
            return;
        }
        for (index, &may_hold) in known.may_hold.iter().enumerate().skip(1) {
            let mut touched = known.gone.iter().map(|(gone, _)| gone).chain(&known.empty);
            if may_hold && !touched.any(|place| place.local.0 as usize == index) {
                let place: String = self.text(&Place::of(LocalId(index as u32)));
                self.faults.push(format!("{place}: nobody drops it"));
            }
        }
    }

    /// Memory that a constant asks for and sets itself.
    fn is_reserved(&self) -> bool {
        self.is_constant && self.steps.blocks.len() == 1 && self.steps.blocks[0].steps.is_empty()
    }

    fn has_no_bytes(&self, ty: Ty<'db>) -> bool {
        match ty.kind() {
            TyKind::Never | TyKind::FnDef(..) => true,
            TyKind::Tuple(fields) => fields.as_slice().iter().all(|&field| self.has_no_bytes(field)),
            _ => false,
        }
    }

    fn text(&self, place: &Place<'db>) -> String {
        let local: &Local<'db> = self.steps.local(place.local);
        let mut text: String = format!("_{}", place.local.0);
        if let Some(name) = &local.name {
            let _ = write!(text, " ({name})");
        }
        for part in &place.path {
            let _ = match part {
                Part::Deref => write!(text, ".*"),
                Part::Field(field) => write!(text, ".{field}"),
                Part::Variant(_) => write!(text, ".variant"),
                Part::ConstantIndex { offset, from_end } => {
                    write!(text, "[{}{offset}]", if *from_end { "-" } else { "" })
                }
                Part::Index(_) | Part::IndexInside { .. } | Part::Subslice { .. } => write!(text, "[..]"),
                Part::As(_) => write!(text, ".as"),
            };
        }
        text
    }
}

fn taken_apart(steps: &Steps<'_>) -> Vec<bool> {
    let mut found: Vec<bool> = vec![false; steps.locals.len()];
    for step in steps.blocks.iter().flat_map(|block| &block.steps) {
        let StepKind::Set { value, .. } = &step.kind else { continue };
        for_each_operand(value, &mut |operand| {
            if let Operand::Move(place) = operand {
                found[place.local.0 as usize] |= place.path.iter().any(|part| matches!(part, Part::Variant(_)));
            }
        });
    }
    found
}

impl<'db> Known<'db> {
    /// Adds what is true on another way here. Gives whether that was news.
    fn join(&mut self, other: &Known<'db>) -> bool {
        let mut is_new: bool = false;
        for (mine, &other) in self.is_set.iter_mut().zip(&other.is_set) {
            is_new |= *mine && !other;
            *mine &= other;
        }
        for (mine, &other) in self.may_hold.iter_mut().zip(&other.may_hold) {
            is_new |= !*mine && other;
            *mine |= other;
        }
        for (place, block) in &other.gone {
            if !self.gone.iter().any(|(gone, _)| gone == place) {
                self.gone.push((place.clone(), *block));
                is_new = true;
            }
        }
        if self.dropped != other.dropped {
            self.dropped = None;
        }
        for place in &other.empty {
            if !self.empty.contains(place) {
                self.empty.push(place.clone());
                is_new = true;
            }
        }
        is_new
    }

    fn lose(&mut self, place: &Place<'db>, block: u32) {
        // What is behind a reference belongs to someone else.
        if place.path.is_empty() {
            self.may_hold[place.local.0 as usize] = false;
        }
        if !self.gone.iter().any(|(gone, _)| gone == place) {
            self.gone.push((place.clone(), block));
        }
    }
}

pub fn locals_of<'a>(place: &'a Place<'_>) -> impl Iterator<Item = LocalId> + 'a {
    let indexes = place.path.iter().filter_map(|part| match part {
        Part::Index(local) => Some(*local),
        _ => None,
    });
    std::iter::once(place.local).chain(indexes)
}

/// Whether two places have bytes in common.
pub fn overlap(left: &Place<'_>, right: &Place<'_>) -> bool {
    left.local == right.local && left.path.iter().zip(&right.path).all(|(left, right)| may_be_same(left, right))
}

/// Whether all of `place` lies inside `whole`.
pub fn is_part_of(place: &Place<'_>, whole: &Place<'_>) -> bool {
    place.local == whole.local && place.path.starts_with(&whole.path)
}

fn may_be_same(left: &Part<'_>, right: &Part<'_>) -> bool {
    match (left, right) {
        (
            Part::ConstantIndex { offset: left, from_end: false },
            Part::ConstantIndex { offset: right, from_end: false },
        ) => left == right,
        (
            &Part::ConstantIndex { offset, from_end: false },
            &Part::Subslice { from, to, from_end: false },
        )
        | (
            &Part::Subslice { from, to, from_end: false },
            &Part::ConstantIndex { offset, from_end: false },
        ) => (from.into()..to.into()).contains(&offset),
        (Part::Index(_) | Part::IndexInside { .. } | Part::ConstantIndex { .. } | Part::Subslice { .. }, _) => true,
        _ => left == right,
    }
}
