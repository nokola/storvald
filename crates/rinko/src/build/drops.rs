//! Leaves only the drops that are needed. Up to here every variable is
//! dropped at the end of its scope, moved or not.
//!
//! A value that has moved on every way needs none. One that has moved on some
//! ways gets a flag. One that has moved in parts is dropped part by part.
//!
//! Follows `elaborate_drops.rs` and `elaborate_drop.rs` of rustc_mir_transform
//! (MIT or Apache-2.0).

use hir_def::attrs::AttrFlags;
use hir_def::{AdtId, EnumId, EnumVariantId, VariantId};
use hir_ty::consteval::try_const_usize;
use hir_ty::next_solver::{Ty, TyKind};
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::IntoKind;

use super::moves::{Change, Flow, MovePath, MovePaths, PathId, State, for_each_target};
use super::types::Types;
use super::{Made, OpenBlock, coroutines};
use crate::steps::*;
use crate::world::is_rust_before;

/// Gives how many flags the steps use, or what stopped it.
pub fn settle<'db>(types: &Types<'db>, made: &mut Made<'db>) -> Result<usize, String> {
    let order: Vec<BlockId> = reachable_blocks(&made.blocks);
    let mut sites: Vec<BlockId> = Vec::new();
    let mut dropped: Vec<Place<'db>> = Vec::new();
    for &block in &order {
        if let Some(End::Drop { place, .. }) = &made.blocks[block.0 as usize].end {
            sites.push(block);
            dropped.push(place.clone());
        }
    }
    if sites.is_empty() && made.cleanups.is_empty() {
        return Ok(0);
    }
    let sites_end: usize = dropped.len();
    dropped.extend(made.cleanups.iter().map(|cleanup| cleanup.place.clone()));
    let paths: MovePaths<'db> = MovePaths::new(types, made, &dropped);
    let flow = Flow::new(types, made, &paths, &order);
    let is_in_loop: Vec<bool> = blocks_in_loops(&made.blocks, &order);
    let mut settler = Settler::new(types, made, &paths);
    settler.settle_cleanups(&flow, &order);
    let mut resets: Vec<(BlockId, PathId)> = Vec::new();
    for (&block, place) in sites.iter().zip(&dropped[..sites_end]) {
        let Some(state) = flow.at_end(block) else { continue };
        let &[path] = paths.find(types, place).as_slice() else { continue };
        let reset: Option<BlockId> = is_in_loop[block.0 as usize].then(|| settler.empty_block());
        if let Some(reset) = reset {
            resets.push((reset, path));
        }
        settler.settle_one(block, path, state, reset)?;
    }
    let flags: FxHashMap<PathId, FlagId> = settler.flags;
    if !flags.is_empty() {
        set_flags(made, &paths, &flow, &order, &flags);
        for (block, path) in resets {
            made.blocks[block.0 as usize].steps = flag_steps(&paths, &flags, path, false, Span::default());
        }
    }
    Ok(flags.len())
}

pub(super) struct Settler<'a, 'db> {
    pub types: &'a Types<'db>,
    pub made: &'a mut Made<'db>,
    pub paths: &'a MovePaths<'db>,
    flags: FxHashMap<PathId, FlagId>,
    /// Those of `made.cleanups`, by what is in them.
    pub cleanups: FxHashMap<Cleanup<'db>, CleanupId>,
    /// Of the drop that is worked on.
    span: Span,
    at_panic: Option<CleanupId>,
    /// While a list for a panic is made (`cleanups`): the path that a new value
    /// is for, with that value's local.
    pub replaced: Option<(PathId, LocalId)>,
    /// The same: whether nobody knows which variant is there, of an enum around
    /// the place.
    pub asks_variant: bool,
}

/// A value that is dropped in parts.
#[derive(Clone, Copy)]
pub(super) struct Whole<'a> {
    pub state: &'a State,
    /// The value itself. Of an enum's fields: the enum.
    pub path: PathId,
}

pub(super) struct PartToDrop<'db> {
    pub part: Part<'db>,
    pub ty: Ty<'db>,
    /// `None`: nothing moves out of this part alone. It is there when the whole
    /// is.
    pub path: Option<PathId>,
}

impl<'a, 'db> Settler<'a, 'db> {
    fn new(types: &'a Types<'db>, made: &'a mut Made<'db>, paths: &'a MovePaths<'db>) -> Self {
        let (flags, cleanups) = (FxHashMap::default(), FxHashMap::default());
        Settler { types, made, paths, flags, cleanups, span: Span::default(), at_panic: None, replaced: None, asks_variant: false }
    }

    /// Replaces the drop at the end of `block`. After it everything goes
    /// through `reset`, if there is one.
    fn settle_one(&mut self, block: BlockId, path: PathId, state: &State, reset: Option<BlockId>) -> Result<(), String> {
        let open: &mut OpenBlock<'db> = &mut self.made.blocks[block.0 as usize];
        (self.span, self.at_panic) = (open.end_span, open.end_at_panic.take());
        let Some(End::Drop { then, .. }) = open.end.take() else { return Ok(()) };
        let then: BlockId = match reset {
            Some(reset) => {
                self.made.blocks[reset.0 as usize].end = Some(End::Goto(then));
                reset
            }
            None => then,
        };
        let first: BlockId = self.drop_path(path, state, then)?;
        self.made.blocks[block.0 as usize].end = Some(End::Goto(first));
        Ok(())
    }

    fn empty_block(&mut self) -> BlockId {
        self.made.blocks.push(OpenBlock::new(false));
        BlockId(self.made.blocks.len() as u32 - 1)
    }

    fn ended_block(&mut self, end: End<'db>) -> BlockId {
        let block: BlockId = self.empty_block();
        let open: &mut OpenBlock<'db> = &mut self.made.blocks[block.0 as usize];
        open.end_at_panic = if let End::Drop { .. } = end { self.at_panic } else { None };
        open.end = Some(end);
        open.end_span = self.span;
        block
    }

    pub fn flag(&mut self, path: PathId) -> FlagId {
        let next = FlagId(self.flags.len() as u32);
        *self.flags.entry(path).or_insert(next)
    }

    /// Whether any part of the path may hold a value, and whether any may lack
    /// its one.
    pub fn look_inside(&self, path: PathId, state: &State) -> (bool, bool) {
        let (mut may_hold, mut may_lack) = (false, false);
        self.paths.for_each_inside(path, &mut |inside| {
            may_hold |= state.may_hold(inside);
            may_lack |= state.may_lack(inside);
        });
        (may_hold, may_lack)
    }

    /// Drops what the path still holds, then goes to `then`. Gives the block
    /// that starts with it.
    fn drop_path(&mut self, path: PathId, state: &State, then: BlockId) -> Result<BlockId, String> {
        let (may_hold, may_lack) = self.look_inside(path, state);
        if !may_hold {
            return Ok(then);
        }
        let is_in_parts: bool = !self.paths.get(path).children.is_empty();
        if may_lack && is_in_parts || self.is_running_coroutine(path) {
            return self.drop_in_parts(path, state, then);
        }
        let (place, ty) = (self.paths.get(path).place.clone(), self.paths.get(path).ty);
        let flag: Option<FlagId> = may_lack.then(|| self.flag(path));
        Ok(self.drop_block(place, ty, flag, then))
    }

    /// Whether this is the future whose body it is. At its end only what it
    /// captured is left.
    pub fn is_running_coroutine(&self, path: PathId) -> bool {
        self.made.is_coroutine && self.paths.get(path).place == Place::of(coroutines::ITSELF)
    }

    fn drop_in_parts(&mut self, path: PathId, state: &State, then: BlockId) -> Result<BlockId, String> {
        let ty: Ty<'db> = self.types.normalize(self.paths.get(path).ty);
        let whole = Whole { state, path };
        match ty.kind() {
            TyKind::Adt(..) if ty.is_box() => {
                let place: Place<'db> = self.paths.get(path).place.clone();
                let memory: BlockId = match self.flag_of_rest(whole) {
                    Some(flag) => self.ended_block(End::Drop { place, what: DropWhat::BoxMemory, flag, then }),
                    None => then,
                };
                match self.paths.get(path).child(Part::Deref) {
                    Some(child) => self.drop_path(child, state, memory),
                    None => Ok(memory),
                }
            }
            TyKind::Adt(def, _) if let AdtId::EnumId(id) = def.def_id() => self.drop_variants(whole, id, then),
            _ => {
                let parts: Vec<PartToDrop<'db>> = self.parts_of(path)?;
                self.drop_each(whole, path, &parts, then)
            }
        }
    }

    /// The parts of a value in the order in which they are dropped. Not of an
    /// enum or a `Box`.
    pub fn parts_of(&self, path: PathId) -> Result<Vec<PartToDrop<'db>>, String> {
        let ty: Ty<'db> = self.types.normalize(self.paths.get(path).ty);
        Ok(match ty.kind() {
            TyKind::Adt(def, _) if let Some(id) = VariantId::from_non_enum(def.def_id()) => {
                self.fields_of(ty, Some(path), None, id.fields(self.types.db).len())
            }
            TyKind::Tuple(fields) => self.fields_of(ty, Some(path), None, fields.as_slice().len()),
            TyKind::Closure(..) | TyKind::Coroutine(..) => {
                let captured: Ty<'db> = self.types.captured(ty).ok_or("a closure that captures nothing")?;
                self.fields_of(ty, Some(path), None, captured.as_tuple().map_or(0, |captured| captured.as_slice().len()))
            }
            TyKind::Array(item, count) => {
                let count: Option<u64> =
                    try_const_usize(self.types.db, count).and_then(|count| u64::try_from(count).ok());
                self.items_of(path, item, count.ok_or("an array of unknown length that is moved out of in parts")?)?
            }
            _ => return Err(format!("a `{ty:?}` that is moved out of in parts")),
        })
    }

    /// `path`: the one with the fields, if any has its own. A variant's, where
    /// they are an enum's.
    pub fn fields_of(&self, ty: Ty<'db>, path: Option<PathId>, variant: Option<EnumVariantId>, count: usize) -> Vec<PartToDrop<'db>> {
        let field = |field: u32| {
            let part = Part::Field(field);
            Some(PartToDrop { part, ty: self.types.field(ty, variant, field)?, path: path.and_then(|path| self.paths.get(path).child(part)) })
        };
        (0..count as u32).filter_map(field).collect()
    }

    /// Items between two that something moved out of come together. Rust drops
    /// the first item first since 1.102, and dropped the last one first before.
    fn items_of(&self, of: PathId, item: Ty<'db>, count: u64) -> Result<Vec<PartToDrop<'db>>, String> {
        let place_of = |&(part, child): &(Part<'db>, PathId)| if let Part::ConstantIndex { offset, .. } = part { Some((offset, Some(child))) } else { None };
        let mut touched: Vec<(u64, Option<PathId>)> = self.paths.get(of).children.iter().filter_map(place_of).collect();
        touched.sort_unstable_by_key(|(at, _)| *at);
        let mut parts: Vec<PartToDrop<'db>> = Vec::new();
        let mut from: u64 = 0;
        for (at, path) in touched.into_iter().chain([(count, None)]) {
            let one = |offset: u64, path: Option<PathId>| PartToDrop { part: Part::ConstantIndex { offset, from_end: false }, ty: item, path };
            match at.saturating_sub(from) {
                0 => {}
                1 => parts.push(one(from, None)),
                count => {
                    let part: Part<'db> = Part::subslice(from, at, false).ok_or("a drop of a part of so long an array")?;
                    parts.push(PartToDrop { part, ty: Ty::new_array(self.types.interner(), item, count), path: None });
                }
            }
            parts.extend(path.map(|path| one(at, Some(path))));
            from = at + 1;
        }
        if is_rust_before(self.types.db, self.types.krate, 102) {
            parts.reverse();
        }
        Ok(parts)
    }

    /// Drops the parts, the first one first. When one of them panics, the rest
    /// is dropped too.
    ///
    /// `of`: the path that the parts are of. A variant's, where `whole` is an
    /// enum.
    fn drop_each(&mut self, whole: Whole<'_>, of: PathId, parts: &[PartToDrop<'db>], then: BlockId) -> Result<BlockId, String> {
        let place: &Place<'db> = &self.paths.get(of).place;
        let after_all: Option<CleanupId> = self.at_panic;
        let mut next: BlockId = then;
        for part in parts.iter().rev() {
            if let Some(child) = part.path {
                next = self.drop_path(child, whole.state, next)?;
            } else if self.types.needs_drop(part.ty)
                && let Some(flag) = self.flag_of_rest(whole)
            {
                next = self.drop_block(place.then(part.part), part.ty, flag, next);
            }
            self.at_panic = self.clean_part(whole, place, part, self.at_panic);
        }
        self.at_panic = after_all;
        Ok(next)
    }

    /// `None`: the whole is gone. Else its flag, if it needs one.
    fn flag_of_rest(&mut self, whole: Whole<'_>) -> Option<Option<FlagId>> {
        let is_there: bool = whole.state.may_hold(whole.path);
        is_there.then(|| whole.state.may_lack(whole.path).then(|| self.flag(whole.path)))
    }

    /// Drops what is at `place`, then goes to `then`.
    fn drop_block(&mut self, mut place: Place<'db>, ty: Ty<'db>, flag: Option<FlagId>, then: BlockId) -> BlockId {
        // A `Drop::drop` counts on the address of its value. In a
        // `repr(packed)` struct that can be any, so the value moves first.
        let mut steps: Vec<Step<'db>> = Vec::new();
        if self.is_packed(&place) {
            self.made.locals.push(Local { ty, name: None });
            let to: Place<'db> = Place::of(LocalId(self.made.locals.len() as u32 - 1));
            let value = Value::Use(Operand::Move(std::mem::replace(&mut place, to.clone())));
            steps.push(Step::new(StepKind::Set { to, value }, self.span));
        }
        let block: BlockId = self.ended_block(End::Drop { place, what: DropWhat::All, flag, then });
        self.made.blocks[block.0 as usize].steps = steps;
        block
    }

    /// Whether a place lies in a `repr(packed)` struct.
    fn is_packed(&self, place: &Place<'db>) -> bool {
        let mut found: bool = false;
        let mut variant: Option<EnumVariantId> = None;
        let mut ty: Ty<'db> = self.types.normalize(self.made.locals[place.local.0 as usize].ty);
        for &part in &place.path {
            if let TyKind::Adt(def, _) = ty.kind() {
                found |= AttrFlags::repr(self.types.db, def.def_id()).is_some_and(|repr| repr.packed());
            }
            let next: Option<Ty<'db>> = match part {
                Part::Field(field) => self.types.field(ty, variant, field),
                Part::Variant(id) => {
                    variant = Some(id);
                    continue;
                }
                Part::Deref => {
                    found = false;
                    ty.boxed_ty()
                }
                Part::ConstantIndex { .. } => ty.builtin_index(),
                Part::Subslice { .. } | Part::Index(_) | Part::IndexInside { .. } | Part::As(_) => None,
            };
            let Some(next) = next else { return false };
            (ty, variant) = (self.types.normalize(next), None);
        }
        found
    }

    /// Looks at which variant is there, and drops what is left of that one.
    fn drop_variants(&mut self, whole: Whole<'_>, id: EnumId, then: BlockId) -> Result<BlockId, String> {
        let (types, paths) = (self.types, self.paths);
        let path: &MovePath<'db> = paths.get(whole.path);
        let number_ty: Ty<'db> = types.discriminant(id.into());
        let mut targets: Vec<(u128, BlockId)> = Vec::with_capacity(path.children.len());
        let mut others_need_drop: bool = false;
        let variants = &id.enum_variants(types.db).variants;
        for &(variant, _) in variants.values() {
            let count: usize = VariantId::from(variant).fields(types.db).len();
            let Some(child) = path.child(Part::Variant(variant)) else {
                let mut fields = (0..count as u32).filter_map(|field| types.field(path.ty, Some(variant), field));
                others_need_drop |= fields.any(|ty| types.needs_drop(ty));
                continue;
            };
            let first: BlockId = match whole.state.may_hold(child) {
                true => self.drop_each(whole, child, &self.fields_of(path.ty, Some(child), Some(variant), count), then)?,
                false => then,
            };
            let number: Option<u128> = types.variant_number(variant, number_ty);
            targets.push((number.ok_or("an enum whose variants' numbers it can't work out")?, first));
        }
        let otherwise: BlockId = match others_need_drop {
            true if let Some(flag) = self.flag_of_rest(whole) => self.drop_block(path.place.clone(), path.ty, flag, then),
            _ => then,
        };
        if variants.len() == 1 {
            return Ok(targets.first().map_or(otherwise, |&(_, only)| only));
        }
        if otherwise == then && targets.iter().all(|&(_, first)| first == then) {
            return Ok(then);
        }
        self.made.locals.push(Local { ty: number_ty, name: None });
        let number: Place<'db> = Place::of(LocalId(self.made.locals.len() as u32 - 1));
        let value = Operand::Copy(number.clone());
        let block: BlockId = self.ended_block(End::Switch { value, targets, otherwise });
        let kind = StepKind::Set { to: number, value: Value::Discriminant(path.place.clone()) };
        self.made.blocks[block.0 as usize].steps.push(Step::new(kind, self.span));
        Ok(block)
    }
}

/// Has every flag follow its place: true once it holds a value, false once
/// that has moved.
fn set_flags<'db>(
    made: &mut Made<'db>,
    paths: &MovePaths<'db>,
    flow: &Flow,
    order: &[BlockId],
    flags: &FxHashMap<PathId, FlagId>,
) {
    for &block in order {
        let changes: &[Change] = flow.changes(block);
        if changes.is_empty() {
            continue;
        }
        let steps: Vec<Step<'db>> = std::mem::take(&mut made.blocks[block.0 as usize].steps);
        let count = steps.len() as u32;
        let mut with_flags: Vec<Step<'db>> = Vec::with_capacity(steps.len() + changes.len());
        let mut changes = changes.iter().peekable();
        for (index, step) in steps.into_iter().enumerate() {
            let span: Span = step.span;
            with_flags.push(step);
            while let Some(change) = changes.next_if(|change| change.step == index as u32) {
                with_flags.extend(flag_steps(paths, flags, change.path, change.holds, span));
            }
        }
        let span: Span = made.blocks[block.0 as usize].end_span;
        // What a call takes is gone before it. A drop looks at its flag first,
        // and `resets` has the steps after it.
        let is_call: bool = matches!(made.blocks[block.0 as usize].end, Some(End::Call(_)));
        let mut after: Vec<Step<'db>> = Vec::new();
        for change in changes.filter(|change| change.step == count && is_call) {
            let steps: Vec<Step<'db>> = flag_steps(paths, flags, change.path, change.holds, span);
            if change.holds { after.extend(steps) } else { with_flags.extend(steps) }
        }
        made.blocks[block.0 as usize].steps = with_flags;
        if !after.is_empty() {
            add_after_call(made, block, after);
        }
    }
    let mut at_start: Vec<Step<'db>> = Vec::new();
    for param in 1..=made.param_count {
        if let Some(path) = paths.root(LocalId(param as u32)) {
            at_start.extend(flag_steps(paths, flags, path, true, Span::default()));
        }
    }
    made.blocks[START.0 as usize].steps.splice(0..0, at_start);
}

/// Runs steps once the call at the end of `block` is back.
fn add_after_call<'db>(made: &mut Made<'db>, block: BlockId, steps: Vec<Step<'db>>) {
    let new = BlockId(made.blocks.len() as u32);
    let Some(End::Call(Call { then: Some(then), .. })) = &mut made.blocks[block.0 as usize].end else { return };
    let after: BlockId = std::mem::replace(then, new);
    let mut open: OpenBlock<'db> = OpenBlock::new(false);
    open.steps = steps;
    open.end = Some(End::Goto(after));
    made.blocks.push(open);
}

/// Sets the flags of a path and of all inside it.
fn flag_steps<'db>(
    paths: &MovePaths<'db>,
    flags: &FxHashMap<PathId, FlagId>,
    path: PathId,
    to: bool,
    span: Span,
) -> Vec<Step<'db>> {
    let mut steps: Vec<Step<'db>> = Vec::new();
    paths.for_each_inside(path, &mut |inside| {
        if let Some(&flag) = flags.get(&inside) {
            steps.push(Step::new(StepKind::SetFlag { flag, to }, span));
        }
    });
    steps
}

/// The blocks a way leads to, each before those after it where there is no
/// loop.
pub fn reachable_blocks(blocks: &[OpenBlock<'_>]) -> Vec<BlockId> {
    let mut is_seen: Vec<bool> = vec![false; blocks.len()];
    is_seen[START.0 as usize] = true;
    let mut order: Vec<BlockId> = Vec::with_capacity(blocks.len());
    // A block, and those after it that are still to be looked at.
    let mut open: Vec<(BlockId, Vec<BlockId>)> = vec![(START, targets_of(&blocks[START.0 as usize]))];
    while let Some((block, targets)) = open.last_mut() {
        match targets.pop() {
            Some(next) => {
                if !std::mem::replace(&mut is_seen[next.0 as usize], true) {
                    let targets: Vec<BlockId> = targets_of(&blocks[next.0 as usize]);
                    open.push((next, targets));
                }
            }
            None => {
                order.push(*block);
                open.pop();
            }
        }
    }
    order.reverse();
    order
}

fn targets_of(block: &OpenBlock<'_>) -> Vec<BlockId> {
    let mut targets: Vec<BlockId> = Vec::new();
    if let Some(end) = &block.end {
        for_each_target(end, |to| targets.push(to));
    }
    targets
}

/// By block, whether it may run more than once. Also says yes to some blocks
/// that only lie between those of a loop.
fn blocks_in_loops(blocks: &[OpenBlock<'_>], order: &[BlockId]) -> Vec<bool> {
    let mut rank: Vec<usize> = vec![0; blocks.len()];
    for (index, block) in order.iter().enumerate() {
        rank[block.0 as usize] = index;
    }
    let mut is_in_loop: Vec<bool> = vec![false; blocks.len()];
    for (index, block) in order.iter().enumerate() {
        for to in targets_of(&blocks[block.0 as usize]) {
            let first: usize = rank[to.0 as usize];
            if first <= index {
                order[first..=index].iter().for_each(|inside| is_in_loop[inside.0 as usize] = true);
            }
        }
    }
    is_in_loop
}
