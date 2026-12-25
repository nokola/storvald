//! Gives each field of a struct, a tuple, an enum or a short array a local of
//! its own.
//!
//! Needed because machine code keeps a local of more than two numbers in
//! memory, and reads and writes it there each time. A field of its own is in a
//! register: this is what makes an iterator as fast as a loop that counts.
//!
//! An enum becomes a local for the number of its variant and one for each
//! field of each variant.

use std::cell::RefCell;

use hir_def::{AdtId, EnumVariantId, VariantId};
use hir_ty::next_solver::{Ty, TyKind};
use rustc_hash::FxHashMap;
use rustc_layout::BackendRepr;
use rustc_type_ir::inherent::{GenericArgs as _, IntoKind};

use super::locals::About;
use super::types::{type_of_operand, type_of_place};
use crate::code::low_bytes;
use crate::refusal::Refusal;
use crate::steps::visit::Access;
use crate::steps::*;
use crate::world::{TypeLayout, World};

/// More fields than this stay together.
const FIELDS_AT_MOST: usize = 16;
/// The same for the items of an array: `[f32; 4]`, two rows of three.
const ITEMS_AT_MOST: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Piece {
    Field(u32),
    Item(u32),
    /// A field of an enum's variant.
    OfVariant(EnumVariantId, u32),
    /// Which variant it is.
    Number,
}

impl Piece {
    /// Of a whole that is no enum.
    fn part<'db>(self) -> Option<Part<'db>> {
        match self {
            Piece::Field(field) => Some(Part::Field(field)),
            Piece::Item(item) => Some(Part::ConstantIndex { offset: u64::from(item), from_end: false }),
            Piece::OfVariant(..) | Piece::Number => None,
        }
    }
}

/// What the steps do with a local as a whole, and with its fields.
#[derive(Clone, Debug, Default)]
struct Uses {
    /// Something needs it as one, or a part of it that is no field.
    is_blocked: bool,
    /// Writes that the fields can take one by one.
    good_writes: u32,
    field_uses: u32,
    /// Where it has to be put together first, or taken apart.
    bad_uses: u32,
    /// Of an enum: the locals its whole value goes to. They must be split too.
    goes_to: Vec<LocalId>,
    /// The locals that it becomes a field of. As good as a field's use when
    /// they are split too, and else a bad one.
    goes_into: Vec<LocalId>,
}

impl Uses {
    /// `is_blocked`: by `LocalId`, as far as it is known.
    fn stays_whole(&self, is_blocked: &[bool]) -> bool {
        let is_whole = |to: &&LocalId| is_blocked[to.0 as usize];
        let into_whole: u32 = self.goes_into.iter().filter(is_whole).count() as u32;
        let bad_uses: u32 = self.bad_uses + into_whole;
        let good_uses: u32 = self.good_writes + self.field_uses + self.goes_into.len() as u32 - into_whole;
        self.is_blocked || self.good_writes == 0 || (bad_uses > 0 && good_uses <= 2 * bad_uses) || self.goes_to.iter().any(|to| is_blocked[to.0 as usize])
    }
}

struct Split<'db> {
    pieces: Vec<(Piece, LocalId)>,
    /// Makes the whole out of its fields. `None`: an enum.
    whole: Option<Aggregate<'db>>,
}

/// Whether anything is different now.
pub(super) fn split<'db>(world: &World<'db>, steps: &mut Steps<'db>, about: &[About], known: &HasParts<'db>) -> bool {
    let candidates: Vec<bool> = (0..steps.locals.len()).map(|index| index > steps.param_count && about[index].writes > 0 && has_parts(world, known, steps.locals[index].ty)).collect();
    if !candidates.contains(&true) {
        return false;
    }
    let stays_whole: Vec<bool> = stay_whole(world, steps, &candidates);
    let mut splitter = Splitter { world, splits: FxHashMap::default(), locals: std::mem::take(&mut steps.locals) };
    for (index, stays_whole) in stays_whole.iter().enumerate() {
        if !stays_whole
            && let Ok(split) = splitter.pieces_of(splitter.locals[index].ty)
        {
            splitter.splits.insert(LocalId(index as u32), split);
        }
    }
    let has_changed: bool = !splitter.splits.is_empty();
    if has_changed {
        for index in 0..steps.blocks.len() {
            splitter.block(&mut steps.blocks, index);
        }
        steps.cleanups.iter_mut().for_each(|cleanup| splitter.cleanup(cleanup));
    }
    steps.locals = splitter.locals;
    has_changed
}

fn is_enum(ty: Ty<'_>) -> bool {
    matches!(ty.kind(), TyKind::Adt(adt, _) if matches!(adt.def_id(), AdtId::EnumId(_)))
}

/// Whether a type has parts for locals of their own, by type.
pub(super) type HasParts<'db> = RefCell<FxHashMap<Ty<'db>, bool>>;

fn has_parts<'db>(world: &World<'db>, known: &HasParts<'db>, ty: Ty<'db>) -> bool {
    // Most locals: a number, a reference.
    if !matches!(ty.kind(), TyKind::Tuple(_) | TyKind::Closure(..) | TyKind::Array(..) | TyKind::Adt(..)) {
        return false;
    }
    // For what it notes: the same types decide.
    _ = world.layout(ty);
    if let Some(known) = known.borrow().get(&ty) {
        return *known;
    }
    let has_parts: bool = finds_parts(world, ty);
    known.borrow_mut().insert(ty, has_parts);
    has_parts
}

fn finds_parts<'db>(world: &World<'db>, ty: Ty<'db>) -> bool {
    let (count, at_most): (usize, usize) = match ty.kind() {
        TyKind::Tuple(items) => (items.as_slice().len(), FIELDS_AT_MOST),
        TyKind::Closure(_, args) => (args.as_closure().tupled_upvars_ty().as_tuple().map_or(0, |items| items.as_slice().len()), FIELDS_AT_MOST),
        TyKind::Array(_, count) => (world.usize_of(count).ok().and_then(|count| usize::try_from(count).ok()).unwrap_or(usize::MAX), ITEMS_AT_MOST),
        TyKind::Adt(adt, _) => match adt.def_id() {
            AdtId::StructId(id) => (field_count(world, id.into()) as usize, FIELDS_AT_MOST),
            AdtId::EnumId(_) => {
                let variants: Vec<EnumVariantId> = world.enum_variants(ty).unwrap_or_default();
                (1 + variants.into_iter().map(|variant| field_count(world, variant.into()) as usize).sum::<usize>(), FIELDS_AT_MOST)
            }
            AdtId::UnionId(_) => return false,
        },
        _ => return false,
    };
    let is_vector = |of: &TypeLayout<'db>| matches!(of.repr(), BackendRepr::SimdVector { .. } | BackendRepr::SimdScalableVector { .. });
    count <= at_most && world.layout(ty).is_ok_and(|of| !of.has_no_bytes() && !of.is_uninhabited() && !is_vector(&of))
}

fn field_count(world: &World<'_>, variant: VariantId) -> u32 {
    variant.fields(world.db).fields().len() as u32
}

// ---- which locals

/// By `LocalId`.
fn stay_whole<'db>(world: &World<'db>, steps: &mut Steps<'db>, candidates: &[bool]) -> Vec<bool> {
    let locals: Vec<Local<'db>> = std::mem::take(&mut steps.locals);
    let mut count = Counter { world, locals: &locals, candidates, uses: candidates.iter().map(|is_one| Uses { is_blocked: !is_one, ..Uses::default() }).collect() };
    for block in &mut steps.blocks {
        for step in &mut block.steps {
            count.step(&mut step.kind);
        }
        visit::places_of_end(&mut block.end, &mut |place, access| count.whole_or_part(place, access));
    }
    let are_for_calls: Vec<bool> = are_for_calls(steps);
    steps.cleanups.iter().zip(are_for_calls).for_each(|(cleanup, is_for_call)| count.cleanup(cleanup, is_for_call));
    let uses: Vec<Uses> = count.uses;
    steps.locals = locals;
    // One that stays whole can take others with it.
    let mut stays_whole: Vec<bool> = uses.iter().map(|uses| uses.is_blocked).collect();
    loop {
        let more: Vec<usize> = (0..uses.len()).filter(|index| !stays_whole[*index] && uses[*index].stays_whole(&stays_whole)).collect();
        if more.is_empty() {
            return stays_whole;
        }
        more.into_iter().for_each(|index| stays_whole[index] = true);
    }
}

/// By `CleanupId`: whether a call that comes back names it for a panic.
fn are_for_calls(steps: &Steps<'_>) -> Vec<bool> {
    let mut are_for_calls: Vec<bool> = vec![false; steps.cleanups.len()];
    for block in &steps.blocks {
        let mut next: Option<CleanupId> = match &block.end {
            End::Call(Call { then: Some(_), .. }) | End::Drop { .. } => block.end_at_panic,
            _ => None,
        };
        while let Some(id) = next.filter(|id| !std::mem::replace(&mut are_for_calls[id.0 as usize], true)) {
            next = steps.cleanups[id.0 as usize].then;
        }
    }
    are_for_calls
}

struct Counter<'a, 'db> {
    world: &'a World<'db>,
    locals: &'a [Local<'db>],
    candidates: &'a [bool],
    uses: Vec<Uses>,
}

impl<'db> Counter<'_, 'db> {
    fn is_whole(&self, place: &Place<'db>) -> bool {
        place.path.is_empty() && self.candidates[place.local.0 as usize]
    }

    fn step(&mut self, kind: &mut StepKind<'db>) {
        let StepKind::Set { to, value } = kind else {
            visit::places_of_step(kind, &mut |place, access| self.whole_or_part(place, access));
            return;
        };
        match value {
            Value::Use(Operand::Copy(from) | Operand::Move(from)) => {
                let is_same_type: bool = self.type_of(to).is_some_and(|ty| self.type_of(from) == Some(ty));
                if !is_same_type {
                    self.whole_or_part(from, Access::Read);
                    self.whole_or_part(to, Access::Write);
                    return;
                }
                let is_to_whole: bool = self.is_whole(to);
                if self.is_whole(from) {
                    let uses: &mut Uses = &mut self.uses[from.local.0 as usize];
                    uses.field_uses += 1;
                    if is_enum(self.locals[from.local.0 as usize].ty) {
                        match is_to_whole {
                            true => uses.goes_to.push(to.local),
                            false => uses.is_blocked = true,
                        }
                    }
                } else {
                    self.whole_or_part(from, Access::Read);
                }
                match is_to_whole {
                    true => self.uses[to.local.0 as usize].good_writes += 1,
                    false => self.whole_or_part(to, Access::Write),
                }
            }
            Value::Repeat { item, .. } if self.is_whole(to) && self.is_of_items(to, item) => {
                self.uses[to.local.0 as usize].good_writes += 1;
                if let Operand::Copy(place) | Operand::Move(place) = item {
                    self.whole_or_part(place, Access::Read);
                }
            }
            Value::Aggregate { of, fields } if self.is_whole(to) && type_of_aggregate(of) == self.locals[to.local.0 as usize].ty => {
                self.uses[to.local.0 as usize].good_writes += 1;
                for field in fields {
                    let (Operand::Copy(place) | Operand::Move(place)) = field else { continue };
                    // It goes into a local of its own.
                    match self.is_whole(place) && !is_enum(self.locals[place.local.0 as usize].ty) {
                        true => self.uses[place.local.0 as usize].goes_into.push(to.local),
                        false => self.whole_or_part(place, Access::Read),
                    }
                }
            }
            _ => visit::places_of_step(kind, &mut |place, access| self.whole_or_part(place, access)),
        }
    }

    /// What a panic drops is written to memory right before it. Not when a
    /// call that comes back needs it there: that would write it each time.
    fn cleanup(&mut self, cleanup: &Cleanup<'db>, is_for_call: bool) {
        if is_for_call || !self.can_come_late(&cleanup.place) {
            self.whole_or_part(&cleanup.place, Access::AtPanic);
        }
        if cleanup.asks_variant {
            self.uses[cleanup.place.local.0 as usize].is_blocked = true;
        }
        for part in &cleanup.parts {
            if let Operand::Copy(place) | Operand::Move(place) = &part.value
                && !self.can_come_late(place)
            {
                self.whole_or_part(place, Access::Read);
            }
        }
    }

    fn can_come_late(&self, place: &Place<'db>) -> bool {
        self.is_whole(place) && !is_enum(self.locals[place.local.0 as usize].ty)
    }

    fn type_of(&self, place: &Place<'db>) -> Option<Ty<'db>> {
        type_of_place(self.world, self.locals, place)
    }

    /// Whether `item` has the type of the array's items.
    fn is_of_items(&self, array: &Place<'db>, item: &Operand<'db>) -> bool {
        is_of_items(self.world, self.locals, array.local, item)
    }

    /// Any use that has no way of its own above.
    fn whole_or_part(&mut self, place: &Place<'db>, access: Access) {
        let index: usize = place.local.0 as usize;
        if !self.candidates[index] {
            return;
        }
        let is_enum: bool = is_enum(self.locals[index].ty);
        let uses: &mut Uses = &mut self.uses[index];
        match (place.path.as_slice(), is_enum) {
            ([], _) if matches!(access, Access::Address | Access::AtPanic) => uses.is_blocked = true,
            ([Part::ConstantIndex { from_end: false, .. }, ..], false) if access != Access::Address || !visit::is_in_local(place) => match access {
                Access::Write if visit::is_in_local(place) => uses.good_writes += 1,
                _ => uses.field_uses += 1,
            },
            ([], true) if access == Access::Ask => uses.field_uses += 1,
            ([], true) if access != Access::Write => uses.is_blocked = true,
            ([], false) if access == Access::Ask => uses.is_blocked = true,
            ([], _) => uses.bad_uses += 1,
            ([Part::Field(_), ..], false) | ([Part::Variant(_), Part::Field(_), ..], true) => match access {
                Access::Write if visit::is_in_local(place) => uses.good_writes += 1,
                _ => uses.field_uses += 1,
            },
            _ => uses.is_blocked = true,
        }
    }
}

fn is_of_items<'db>(world: &World<'db>, locals: &[Local<'db>], array: LocalId, item: &Operand<'db>) -> bool {
    matches!(locals[array.0 as usize].ty.kind(), TyKind::Array(of, _) if type_of_operand(world, locals, item) == Some(of))
}

fn type_of_aggregate<'db>(of: &Aggregate<'db>) -> Ty<'db> {
    match of {
        Aggregate::Array(ty) | Aggregate::Tuple(ty) | Aggregate::Closure(ty) | Aggregate::Adt { ty, .. } | Aggregate::Union { ty, .. } => *ty,
    }
}

// ---- the new steps

struct Splitter<'a, 'db> {
    world: &'a World<'db>,
    splits: FxHashMap<LocalId, Split<'db>>,
    locals: Vec<Local<'db>>,
}

/// Where new steps go, and what they have from the one they are made of.
struct Out<'a, 'db> {
    steps: &'a mut Vec<Step<'db>>,
    span: Span,
    at_panic: Option<CleanupId>,
}

impl<'db> Out<'_, 'db> {
    fn push(&mut self, kind: StepKind<'db>) {
        self.steps.push(Step { kind, span: self.span, at_panic: self.at_panic });
    }
}

impl<'db> Splitter<'_, 'db> {
    fn new_local(&mut self, ty: Ty<'db>) -> LocalId {
        self.locals.push(Local { ty, name: None });
        LocalId(self.locals.len() as u32 - 1)
    }

    fn pieces_of(&mut self, ty: Ty<'db>) -> Result<Split<'db>, Refusal> {
        let (pieces, whole): (Vec<Piece>, Option<Aggregate<'db>>) = match ty.kind() {
            TyKind::Tuple(items) => ((0..items.as_slice().len() as u32).map(Piece::Field).collect(), Some(Aggregate::Tuple(ty))),
            TyKind::Array(_, count) => ((0..self.world.usize_of(count)? as u32).map(Piece::Item).collect(), Some(Aggregate::Array(ty))),
            TyKind::Closure(_, args) => {
                let captured: usize = args.as_closure().tupled_upvars_ty().as_tuple().map_or(0, |items| items.as_slice().len());
                ((0..captured as u32).map(Piece::Field).collect(), Some(Aggregate::Closure(ty)))
            }
            TyKind::Adt(adt, _) => match adt.def_id() {
                AdtId::StructId(id) => {
                    let variant: VariantId = id.into();
                    ((0..field_count(self.world, variant)).map(Piece::Field).collect(), Some(Aggregate::Adt { variant, ty }))
                }
                AdtId::EnumId(_) => {
                    let variants: Vec<EnumVariantId> = self.world.enum_variants(ty).unwrap_or_default();
                    variants.iter().try_for_each(|variant| self.world.discriminant(*variant).map(|_| ()))?;
                    let fields = variants.into_iter().flat_map(|variant| (0..field_count(self.world, variant.into())).map(move |field| Piece::OfVariant(variant, field)));
                    (std::iter::once(Piece::Number).chain(fields).collect(), None)
                }
                AdtId::UnionId(_) => return Err(Refusal::anywhere("the fields of a union one by one")),
            },
            _ => return Err(Refusal::anywhere("the fields of something without any")),
        };
        let types: Vec<Ty<'db>> = pieces
            .iter()
            .map(|piece| match piece {
                Piece::Field(field) | Piece::Item(field) => self.world.field_type(ty, None, *field),
                Piece::OfVariant(variant, field) => self.world.field_type(ty, Some(*variant), *field),
                Piece::Number => Ok(self.world.discriminant_type(ty)),
            })
            .collect::<Result<_, _>>()?;
        types.iter().try_for_each(|ty| self.world.layout(*ty).map(|_| ()))?;
        Ok(Split { pieces: pieces.into_iter().zip(types).map(|(piece, ty)| (piece, self.new_local(ty))).collect(), whole })
    }

    fn block(&mut self, blocks: &mut Vec<Block<'db>>, index: usize) {
        let old: Vec<Step<'db>> = std::mem::take(&mut blocks[index].steps);
        let mut steps: Vec<Step<'db>> = Vec::with_capacity(old.len());
        for step in old {
            let mut out = Out { steps: &mut steps, span: step.span, at_panic: step.at_panic };
            match step.kind {
                StepKind::SetFlag { .. } => out.push(step.kind),
                StepKind::Set { to, value } => self.set(&mut out, to, value),
                StepKind::Intrinsic(mut call) => {
                    let taken: Option<(LocalId, Place<'db>)> = self.call(&mut out, &mut call);
                    out.push(StepKind::Intrinsic(call));
                    if let Some((to, from)) = taken {
                        self.take_apart(&mut out, to, &Operand::Move(from));
                    }
                }
            }
        }
        let (span, at_panic) = (blocks[index].end_span, blocks[index].end_at_panic);
        let mut out = Out { steps: &mut steps, span, at_panic };
        let mut end: End<'db> = std::mem::replace(&mut blocks[index].end, End::Return);
        match &mut end {
            End::Switch { value, .. } => self.operand(&mut out, value),
            End::Drop { place, .. } => {
                let mut whole: Operand<'db> = Operand::Move(place.clone());
                self.operand(&mut out, &mut whole);
                if let Operand::Move(whole) = whole {
                    *place = whole;
                }
            }
            End::Call(call) => {
                let taken: Option<(LocalId, Place<'db>)> = self.call(&mut out, call);
                if let (Some((to, from)), Some(then)) = (taken, call.then) {
                    let mut after: Vec<Step<'db>> = Vec::new();
                    self.take_apart(&mut Out { steps: &mut after, span, at_panic: None }, to, &Operand::Move(from));
                    blocks.push(Block { steps: after, end: End::Goto(then), end_span: span, end_at_panic: None });
                    call.then = Some(BlockId(blocks.len() as u32 - 1));
                }
            }
            End::Goto(_) | End::Return | End::Unreachable { .. } | End::Refused(_) => {}
        }
        (blocks[index].steps, blocks[index].end) = (steps, end);
    }

    /// Of a call that returns a value to take apart: the local it is for, and
    /// where the call puts it now.
    fn call(&mut self, out: &mut Out<'_, 'db>, call: &mut Call<'db>) -> Option<(LocalId, Place<'db>)> {
        if let Callee::Pointer(pointer) = &mut call.what {
            self.operand(out, pointer);
        }
        call.args.iter_mut().for_each(|arg| self.operand(out, arg));
        if !self.is_split(&call.to) {
            self.place(&mut call.to);
            return None;
        }
        let whole: LocalId = self.new_local(self.locals[call.to.local.0 as usize].ty);
        let to: Place<'db> = std::mem::replace(&mut call.to, Place::of(whole));
        Some((to.local, Place::of(whole)))
    }

    fn has_type(&self, operand: &Operand<'db>, ty: Ty<'db>) -> bool {
        type_of_operand(self.world, &self.locals, operand) == Some(ty)
    }

    fn is_split(&self, place: &Place<'db>) -> bool {
        place.path.is_empty() && self.splits.contains_key(&place.local)
    }

    /// The same place in the field's own local.
    fn place(&self, place: &mut Place<'db>) {
        let Some(split) = self.splits.get(&place.local) else { return };
        let (piece, skip): (Piece, usize) = match place.path.as_slice() {
            [Part::Field(field), ..] => (Piece::Field(*field), 1),
            [Part::ConstantIndex { offset, from_end: false }, ..] => (Piece::Item(*offset as u32), 1),
            [Part::Variant(variant), Part::Field(field), ..] => (Piece::OfVariant(*variant, *field), 2),
            _ => return,
        };
        if let Some((_, local)) = split.pieces.iter().find(|(one, _)| *one == piece) {
            *place = Place { local: *local, path: place.path[skip..].iter().copied().collect() };
        }
    }

    fn cleanup(&mut self, cleanup: &mut Cleanup<'db>) {
        if self.is_split(&cleanup.place) {
            let whole: Place<'db> = cleanup.place.clone();
            cleanup.place = Place::of(self.new_local(self.locals[whole.local.0 as usize].ty));
            cleanup.parts = vec![CleanupPart { path: Path::new(), value: Operand::Copy(whole) }];
        }
        self.place(&mut cleanup.place);
        for mut part in std::mem::take(&mut cleanup.parts) {
            match &mut part.value {
                Operand::Copy(place) | Operand::Move(place) if self.is_split(place) => {
                    let pieces = self.splits[&place.local].pieces.iter().filter(|(_, local)| !self.has_no_bytes(*local));
                    cleanup.parts.extend(pieces.filter_map(|(piece, local)| {
                        let mut path = part.path.clone();
                        path.push(piece.part()?);
                        Some(CleanupPart { path, value: Operand::Copy(Place::of(*local)) })
                    }));
                    continue;
                }
                Operand::Copy(place) | Operand::Move(place) => self.place(place),
                Operand::Constant(_) => {}
            }
            cleanup.parts.push(part);
        }
    }

    fn operand(&mut self, out: &mut Out<'_, 'db>, operand: &mut Operand<'db>) {
        let (Operand::Copy(place) | Operand::Move(place)) = operand else { return };
        if !self.is_split(place) {
            return self.place(place);
        }
        let ty: Ty<'db> = self.locals[place.local.0 as usize].ty;
        let value: Option<Value<'db>> = self.put_together(place.local);
        let whole: LocalId = self.new_local(ty);
        if let Some(value) = value {
            out.push(StepKind::Set { to: Place::of(whole), value });
        }
        *operand = Operand::Move(Place::of(whole));
    }

    /// The whole value out of its fields. `None`: an enum, which `uses` never
    /// lets come here.
    fn put_together(&self, local: LocalId) -> Option<Value<'db>> {
        let split: &Split<'db> = &self.splits[&local];
        Some(Value::Aggregate { of: split.whole.clone()?, fields: split.pieces.iter().map(|(_, piece)| Operand::Copy(Place::of(*piece))).collect() })
    }

    fn set(&mut self, out: &mut Out<'_, 'db>, mut to: Place<'db>, mut value: Value<'db>) {
        match &mut value {
            Value::Use(from @ (Operand::Copy(_) | Operand::Move(_))) if self.is_split(&to) && self.has_type(from, self.locals[to.local.0 as usize].ty) => return self.take_apart(out, to.local, from),
            Value::Use(Operand::Copy(from) | Operand::Move(from)) if self.is_split(from) => {
                if let Some(whole) = self.put_together(from.local) {
                    self.place(&mut to);
                    out.push(StepKind::Set { to, value: whole });
                }
                return;
            }
            Value::Aggregate { of, fields } if self.is_split(&to) && type_of_aggregate(of) == self.locals[to.local.0 as usize].ty => {
                let fields: Vec<Operand<'db>> = std::mem::take(fields);
                let variant: Option<EnumVariantId> = match of {
                    Aggregate::Adt { variant: VariantId::EnumVariantId(id), .. } => Some(*id),
                    _ => None,
                };
                let is_array: bool = matches!(of, Aggregate::Array(_));
                return self.fill_fields(out, to.local, variant, is_array, fields);
            }
            Value::Repeat { item, .. } if self.is_split(&to) && is_of_items(self.world, &self.locals, to.local, item) => {
                let mut item: Operand<'db> = item.clone();
                self.operand(out, &mut item);
                for (_, local) in self.splits[&to.local].pieces.clone() {
                    out.push(StepKind::Set { to: Place::of(local), value: Value::Use(item.clone()) });
                }
                return;
            }
            Value::Discriminant(from) if self.is_split(from) => {
                let number: Option<LocalId> = self.splits[&from.local].pieces.iter().find(|(piece, _)| *piece == Piece::Number).map(|(_, local)| *local);
                if let Some(number) = number {
                    value = Value::Use(Operand::Copy(Place::of(number)));
                }
            }
            Value::Address(place) | Value::Len(place) | Value::Discriminant(place) => self.place(place),
            Value::Use(one) | Value::Repeat { item: one, .. } | Value::Cast { from: one, .. } | Value::Not(one) | Value::Negate(one) => self.operand(out, one),
            Value::Binary { left, right, .. } => {
                self.operand(out, left);
                self.operand(out, right);
            }
            Value::Aggregate { fields, .. } => fields.iter_mut().for_each(|field| self.operand(out, field)),
        }
        if !self.is_split(&to) {
            self.place(&mut to);
            return out.push(StepKind::Set { to, value });
        }
        let whole: LocalId = self.new_local(self.locals[to.local.0 as usize].ty);
        out.push(StepKind::Set { to: Place::of(whole), value });
        self.take_apart(out, to.local, &Operand::Move(Place::of(whole)));
    }

    /// Writes the fields of the value that `from` is into those of `to`.
    fn take_apart(&mut self, out: &mut Out<'_, 'db>, to: LocalId, from: &Operand<'db>) {
        let (Operand::Copy(place) | Operand::Move(place)) = from else { return };
        let mut place: Place<'db> = place.clone();
        let source: Option<Vec<(Piece, LocalId)>> = self.is_split(&place).then(|| self.splits[&place.local].pieces.clone());
        self.place(&mut place);
        let pieces: Vec<(Piece, LocalId)> = self.splits[&to].pieces.clone();
        // `node = *node.next`: all is read before any of it is written.
        let reads_itself: bool = pieces.iter().any(|(_, local)| *local == place.local);
        let mut read: Vec<(LocalId, LocalId)> = Vec::new();
        for (index, (piece, local)) in pieces.into_iter().enumerate() {
            if self.has_no_bytes(local) {
                continue;
            }
            let part = |path: &[Part<'db>]| {
                let mut part: Place<'db> = place.clone();
                part.path.extend(path.iter().copied());
                match from {
                    Operand::Move(_) => Operand::Move(part),
                    _ => Operand::Copy(part),
                }
            };
            let value: Value<'db> = match (&source, piece) {
                (Some(source), _) => Value::Use(Operand::Copy(Place::of(source[index].1))),
                (None, Piece::Field(field)) => Value::Use(part(&[Part::Field(field)])),
                (None, Piece::Item(item)) => Value::Use(part(&[Part::ConstantIndex { offset: u64::from(item), from_end: false }])),
                (None, Piece::OfVariant(variant, field)) => Value::Use(part(&[Part::Variant(variant), Part::Field(field)])),
                (None, Piece::Number) => Value::Discriminant(place.clone()),
            };
            let mut to: LocalId = local;
            if reads_itself {
                to = self.new_local(self.locals[local.0 as usize].ty);
                read.push((local, to));
            }
            out.push(StepKind::Set { to: Place::of(to), value });
        }
        for (local, from) in read {
            out.push(StepKind::Set { to: Place::of(local), value: Value::Use(Operand::Move(Place::of(from))) });
        }
    }

    fn has_no_bytes(&self, local: LocalId) -> bool {
        self.world.layout(self.locals[local.0 as usize].ty).is_ok_and(|of| of.has_no_bytes())
    }

    /// Writes each field on its own. `variant`: which one the fields are of.
    fn fill_fields(&mut self, out: &mut Out<'_, 'db>, to: LocalId, variant: Option<EnumVariantId>, is_array: bool, mut fields: Vec<Operand<'db>>) {
        // `pair = (pair.1, pair.0)`: all is read before any of it is written.
        let reads_itself: bool = fields.iter().any(|field| matches!(field, Operand::Copy(place) | Operand::Move(place) if place.local == to));
        let pieces: Vec<(Piece, LocalId)> = self.splits[&to].pieces.clone();
        let locals: Vec<LocalId> = (0..fields.len() as u32)
            .filter_map(|field| {
                let wanted: Piece = match variant {
                    Some(variant) => Piece::OfVariant(variant, field),
                    None if is_array => Piece::Item(field),
                    None => Piece::Field(field),
                };
                pieces.iter().find(|(piece, _)| *piece == wanted).map(|(_, local)| *local)
            })
            .collect();
        if reads_itself {
            for (field, local) in fields.iter_mut().zip(&locals) {
                let copy: LocalId = self.new_local(self.locals[local.0 as usize].ty);
                self.set(out, Place::of(copy), Value::Use(field.clone()));
                *field = Operand::Move(Place::of(copy));
            }
        }
        for (field, local) in fields.into_iter().zip(locals) {
            if !self.has_no_bytes(local) {
                self.set(out, Place::of(local), Value::Use(field));
            }
        }
        if let Some(variant) = variant
            && let Some((_, number)) = pieces.iter().find(|(piece, _)| *piece == Piece::Number)
        {
            let ty: Ty<'db> = self.locals[number.0 as usize].ty;
            let size: u64 = self.world.layout(ty).map_or(16, |of| of.size_bytes());
            let bits: u128 = low_bytes(self.world.discriminant(variant).unwrap_or_default() as u128, size);
            out.push(StepKind::Set { to: Place::of(*number), value: Value::Use(Operand::Constant(Constant::Bits { bits, ty })) });
        }
    }
}
