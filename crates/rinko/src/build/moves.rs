//! Which places hold a value at each point of the steps.
//!
//! Follows `move_paths/` and `impls/initialized.rs` of rustc_mir_dataflow (MIT
//! or Apache-2.0).

use hir_def::EnumVariantId;
use hir_ty::consteval::try_const_usize;
use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;
use smallvec::SmallVec;

use super::types::Types;
use super::{Made, OpenBlock};
use crate::steps::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PathId(pub u32);

/// A place that is dropped, or that something was moved out of on its own.
pub struct MovePath<'db> {
    pub place: Place<'db>,
    /// Of a variant: the whole enum's.
    pub ty: Ty<'db>,
    /// Parts of it that something was moved out of, or has such a part.
    pub children: SmallVec<[(Part<'db>, PathId); 2]>,
}

/// All of them, each local's as a tree.
pub struct MovePaths<'db> {
    list: Vec<MovePath<'db>>,
    /// By local. Only locals that something drops have one.
    roots: Vec<Option<PathId>>,
}

/// What a step does to a place.
#[derive(Clone, Copy, Debug)]
pub struct Change {
    /// The step's place in its block. For the block's end: how many steps
    /// there are.
    pub step: u32,
    pub path: PathId,
    /// Whether the place holds a value from then on.
    pub holds: bool,
}

/// What may be true of every path at one point. Both can: it depends on the
/// way that was taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    may_hold: SmallVec<[u64; 2]>,
    may_lack: SmallVec<[u64; 2]>,
}

impl State {
    fn new(count: usize) -> State {
        let words: SmallVec<[u64; 2]> = SmallVec::from_elem(0, count.div_ceil(64));
        State { may_hold: words.clone(), may_lack: words }
    }

    pub fn may_hold(&self, path: PathId) -> bool {
        has_bit(&self.may_hold, path)
    }

    pub fn may_lack(&self, path: PathId) -> bool {
        has_bit(&self.may_lack, path)
    }

    pub fn apply(&mut self, paths: &MovePaths<'_>, change: Change) {
        paths.for_each_inside(change.path, &mut |path| self.set(path, change.holds));
    }

    fn set(&mut self, path: PathId, holds: bool) {
        let (word, bit) = (path.0 as usize / 64, 1u64 << (path.0 % 64));
        let (on, off) =
            if holds { (&mut self.may_hold, &mut self.may_lack) } else { (&mut self.may_lack, &mut self.may_hold) };
        on[word] |= bit;
        off[word] &= !bit;
    }

    /// Adds what is true on another way here. Gives whether that was news.
    fn join(&mut self, other: &State) -> bool {
        let mut is_new: bool = false;
        let pairs = (self.may_hold.iter_mut().zip(&other.may_hold)).chain(self.may_lack.iter_mut().zip(&other.may_lack));
        for (mine, other) in pairs {
            is_new |= *other & !*mine != 0;
            *mine |= *other;
        }
        is_new
    }
}

fn has_bit(words: &[u64], path: PathId) -> bool {
    words[path.0 as usize / 64] >> (path.0 % 64) & 1 == 1
}

impl<'db> MovePaths<'db> {
    /// `dropped`: every place that a drop names.
    pub fn new(types: &Types<'db>, made: &Made<'db>, dropped: &[Place<'db>]) -> MovePaths<'db> {
        let mut paths = MovePaths { list: Vec::new(), roots: vec![None; made.locals.len()] };
        for place in dropped.iter().filter(|place| place.path.is_empty()) {
            let root: &mut Option<PathId> = &mut paths.roots[place.local.0 as usize];
            if root.is_none() {
                *root = Some(PathId(paths.list.len() as u32));
                let ty: Ty<'db> = made.locals[place.local.0 as usize].ty;
                paths.list.push(MovePath { place: place.clone(), ty, children: SmallVec::new() });
            }
        }
        for place in &made.moved {
            if !place.path.is_empty() {
                paths.add(types, place);
            }
        }
        paths
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn root(&self, local: LocalId) -> Option<PathId> {
        self.roots[local.0 as usize]
    }

    pub fn get(&self, path: PathId) -> &MovePath<'db> {
        &self.list[path.0 as usize]
    }

    /// Adds the paths down to a place that something is moved out of. Stops
    /// where that place belongs to nobody here: behind a reference.
    fn add(&mut self, types: &Types<'db>, place: &Place<'db>) {
        let Some(root) = self.root(place.local) else { return };
        let mut ends: Vec<(PathId, Option<EnumVariantId>)> = vec![(root, None)];
        for &part in &place.path {
            let mut next: Vec<(PathId, Option<EnumVariantId>)> = Vec::with_capacity(ends.len());
            for (path, variant) in ends {
                let ty: Ty<'db> = types.normalize(self.get(path).ty);
                for (part, part_ty) in parts_of(types, ty, variant, part) {
                    let inside: Option<EnumVariantId> = match part {
                        Part::Variant(id) => Some(id),
                        _ => None,
                    };
                    next.push((self.child(path, part, part_ty), inside));
                }
            }
            ends = next;
        }
    }

    fn child(&mut self, of: PathId, part: Part<'db>, ty: Ty<'db>) -> PathId {
        let parent: &MovePath<'db> = self.get(of);
        if let Some(known) = parent.child(part) {
            return known;
        }
        let place: Place<'db> = parent.place.then(part);
        let new = PathId(self.list.len() as u32);
        self.list.push(MovePath { place, ty, children: SmallVec::new() });
        self.list[of.0 as usize].children.push((part, new));
        new
    }

    /// The paths that are exactly this place: more than one only for some
    /// items of an array.
    pub fn find(&self, types: &Types<'db>, place: &Place<'db>) -> SmallVec<[PathId; 1]> {
        let mut found: SmallVec<[PathId; 1]> = SmallVec::new();
        found.extend(self.root(place.local));
        for &part in &place.path {
            let mut next: SmallVec<[PathId; 1]> = SmallVec::new();
            for path in found {
                let path: &MovePath<'db> = self.get(path);
                if path.children.is_empty() {
                    continue;
                }
                match part {
                    Part::ConstantIndex { .. } | Part::Subslice { .. } => {
                        for (item, _) in parts_of(types, types.normalize(path.ty), None, part) {
                            next.extend(path.child(item));
                        }
                    }
                    _ => next.extend(path.child(part)),
                }
            }
            found = next;
        }
        found
    }

    /// Runs `each` on a path and on every path inside it.
    pub fn for_each_inside(&self, path: PathId, each: &mut impl FnMut(PathId)) {
        each(path);
        for &(_, child) in &self.get(path).children {
            self.for_each_inside(child, each);
        }
    }

    /// Everything the steps of a block and its end do to the paths. A call's
    /// result counts to the end too: there is no way on without it.
    fn add_changes(&self, types: &Types<'db>, block: &OpenBlock<'db>, all: &mut Vec<Change>) {
        for (index, step) in block.steps.iter().enumerate() {
            let StepKind::Set { to, value } = &step.kind else { continue };
            for_each_operand(value, &mut |operand| self.add_move(types, operand, index as u32, all));
            if let Value::Address(place) = value {
                self.add_borrow(types, place, index as u32, all);
            }
            self.add_change(types, to, index as u32, true, all);
        }
        let step = block.steps.len() as u32;
        match &block.end {
            Some(End::Drop { place, .. }) => self.add_change(types, place, step, false, all),
            Some(End::Call(call)) => {
                if let Callee::Pointer(pointer) = &call.what {
                    self.add_move(types, pointer, step, all);
                }
                for operand in &call.args {
                    self.add_move(types, operand, step, all);
                }
                self.add_change(types, &call.to, step, true, all);
            }
            _ => {}
        }
    }

    fn add_move(&self, types: &Types<'db>, operand: &Operand<'db>, step: u32, all: &mut Vec<Change>) {
        if let Operand::Move(place) = operand {
            self.add_change(types, place, step, false, all);
        }
    }

    /// What `for_each_way` found out about an enum may be wrong after someone
    /// has its address: `*(&mut option) = Some(…)`. A borrowed place holds all
    /// of its value, so say that again.
    fn add_borrow(&self, types: &Types<'db>, place: &Place<'db>, step: u32, all: &mut Vec<Change>) {
        if self.root(place.local).is_some() {
            let found = self.find(types, place).into_iter().filter(|&path| !self.get(path).children.is_empty());
            all.extend(found.map(|path| Change { step, path, holds: true }));
        }
    }

    fn add_change(&self, types: &Types<'db>, place: &Place<'db>, step: u32, holds: bool, all: &mut Vec<Change>) {
        if self.root(place.local).is_some() {
            all.extend(self.find(types, place).into_iter().map(|path| Change { step, path, holds }));
        }
    }
}

impl<'db> MovePath<'db> {
    pub fn child(&self, part: Part<'db>) -> Option<PathId> {
        self.children.iter().find(|(known, _)| *known == part).map(|&(_, child)| child)
    }
}

/// The part of a value that a move can take on its own, with its type: more
/// than one for some items of an array, which count from its start then. None
/// for what a value only points at, but for a `Box`.
fn parts_of<'db>(
    types: &Types<'db>,
    ty: Ty<'db>,
    variant: Option<EnumVariantId>,
    part: Part<'db>,
) -> SmallVec<[(Part<'db>, Ty<'db>); 1]> {
    let mut parts: SmallVec<[(Part<'db>, Ty<'db>); 1]> = SmallVec::new();
    match part {
        Part::Field(field) => parts.extend(types.field(ty, variant, field).map(|ty| (part, ty))),
        Part::Variant(_) => parts.push((part, ty)),
        Part::Deref if ty.is_box() => parts.extend(ty.boxed_ty().map(|ty| (part, ty))),
        Part::ConstantIndex { .. } | Part::Subslice { .. } => {
            let TyKind::Array(item, count) = ty.kind() else { return parts };
            let count: Option<u64> = try_const_usize(types.db, count).and_then(|count| u64::try_from(count).ok());
            let (from, to) = match (part, count) {
                (Part::ConstantIndex { offset, from_end: false }, _) => (offset, offset + 1),
                (Part::ConstantIndex { offset, from_end: true }, Some(count)) => (count - offset, count - offset + 1),
                (Part::Subslice { from, to, from_end: false }, _) => (from, to),
                (Part::Subslice { from, to, from_end: true }, Some(count)) => (from, count - to),
                _ => return parts,
            };
            parts.extend((from..to).map(|offset| (Part::ConstantIndex { offset, from_end: false }, item)));
        }
        Part::Deref | Part::Index(_) | Part::As(_) => {}
    }
    parts
}

/// The state at the end of each block, before its end does anything.
pub struct Flow {
    /// By block. `None`: no way leads there.
    at_start: Vec<Option<State>>,
    at_end: Vec<Option<State>>,
    /// Of all blocks, one after the other.
    changes: Vec<Change>,
    /// By block, its own part of `changes`.
    ranges: Vec<std::ops::Range<usize>>,
}

impl Flow {
    /// `order`: the blocks that can be reached, each before those after it
    /// where there is no loop.
    pub fn new<'db>(types: &Types<'db>, made: &Made<'db>, paths: &MovePaths<'db>, order: &[BlockId]) -> Flow {
        let count: usize = made.blocks.len();
        let mut flow = Flow { at_start: Vec::new(), at_end: vec![None; count], changes: Vec::new(), ranges: vec![0..0; count] };
        for &block in order {
            let from: usize = flow.changes.len();
            paths.add_changes(types, &made.blocks[block.0 as usize], &mut flow.changes);
            flow.ranges[block.0 as usize] = from..flow.changes.len();
        }

        let mut start = State::new(paths.len());
        for (local, root) in paths.roots.iter().enumerate() {
            let Some(root) = *root else { continue };
            let is_param: bool = (1..=made.param_count).contains(&local);
            paths.for_each_inside(root, &mut |path| start.set(path, is_param));
        }
        let mut at_start: Vec<Option<State>> = vec![None; count];
        at_start[START.0 as usize] = Some(start);
        let mut is_waiting: Vec<bool> = vec![false; count];
        is_waiting[START.0 as usize] = true;
        while is_waiting.contains(&true) {
            for &block in order {
                if !std::mem::take(&mut is_waiting[block.0 as usize]) {
                    continue;
                }
                let Some(mut state) = at_start[block.0 as usize].clone() else { continue };
                flow.pass(paths, made, block, &mut state);
                for_each_way(types, made, paths, block, &state, &mut |to, state| {
                    let known: &mut Option<State> = &mut at_start[to.0 as usize];
                    let is_new: bool = match known {
                        Some(known) => known.join(state),
                        None => {
                            *known = Some(state.clone());
                            true
                        }
                    };
                    is_waiting[to.0 as usize] |= is_new;
                });
            }
        }
        flow.at_start = at_start;
        flow
    }

    pub fn at_start(&self, block: BlockId) -> Option<&State> {
        self.at_start[block.0 as usize].as_ref()
    }

    pub fn at_end(&self, block: BlockId) -> Option<&State> {
        self.at_end[block.0 as usize].as_ref()
    }

    pub fn changes(&self, block: BlockId) -> &[Change] {
        &self.changes[self.ranges[block.0 as usize].clone()]
    }

    /// Goes through a block, from the state at its start to that after its
    /// end. Notes the one in between.
    fn pass(&mut self, paths: &MovePaths<'_>, made: &Made<'_>, block: BlockId, state: &mut State) {
        let end = made.blocks[block.0 as usize].steps.len() as u32;
        let changes: &[Change] = &self.changes[self.ranges[block.0 as usize].clone()];
        let (before, after) = changes.split_at(changes.partition_point(|change| change.step < end));
        before.iter().for_each(|&change| state.apply(paths, change));
        self.at_end[block.0 as usize] = Some(state.clone());
        after.iter().for_each(|&change| state.apply(paths, change));
    }
}

/// Runs `each` on every block that this one goes on to, with what is true on
/// that way.
///
/// After a look at which variant an enum holds, the others' fields hold
/// nothing. Needed so that `match option { Some(x) => …, None => … }`, which
/// takes the field on one way only, has nothing left to drop after it.
fn for_each_way<'db>(
    types: &Types<'db>,
    made: &Made<'db>,
    paths: &MovePaths<'db>,
    block: BlockId,
    state: &State,
    each: &mut impl FnMut(BlockId, &State),
) {
    let block: &OpenBlock<'db> = &made.blocks[block.0 as usize];
    let Some(end) = &block.end else { return };
    let (End::Switch { targets, otherwise, .. }, Some(numbers)) = (end, tested_variants(types, paths, block)) else {
        return for_each_target(end, |to| each(to, state));
    };
    let mut go = |to: BlockId, is_out: &dyn Fn(u128) -> bool| {
        let mut state: State = state.clone();
        for &(number, child) in &numbers {
            if is_out(number) {
                paths.for_each_inside(child, &mut |path| state.set(path, false));
            }
        }
        each(to, &state);
    };
    for &(bits, to) in targets {
        go(to, &|number| number != bits);
    }
    go(*otherwise, &|number| targets.iter().any(|&(bits, _)| bits == number));
}

/// When a block's end looks at which variant an enum holds: the variants that
/// something is moved out of, by their numbers.
fn tested_variants<'db>(
    types: &Types<'db>,
    paths: &MovePaths<'db>,
    block: &OpenBlock<'db>,
) -> Option<SmallVec<[(u128, PathId); 2]>> {
    let Some(End::Switch { value: Operand::Copy(number), .. }) = &block.end else { return None };
    let StepKind::Set { to, value: Value::Discriminant(place) } = &block.steps.last()?.kind else { return None };
    if to != number {
        return None;
    }
    let path: &MovePath<'db> = paths.get(*paths.find(types, place).first()?);
    let TyKind::Adt(def, _) = types.normalize(path.ty).kind() else { return None };
    let number_ty: Ty<'db> = types.discriminant(def.def_id());
    let mut numbers: SmallVec<[(u128, PathId); 2]> = SmallVec::new();
    for &(part, child) in &path.children {
        if let Part::Variant(id) = part {
            numbers.push((types.variant_number(id, number_ty)?, child));
        }
    }
    (!numbers.is_empty()).then_some(numbers)
}

pub fn for_each_target(end: &End<'_>, mut each: impl FnMut(BlockId)) {
    match end {
        End::Goto(to) | End::Drop { then: to, .. } => each(*to),
        End::Switch { targets, otherwise, .. } => {
            targets.iter().for_each(|&(_, to)| each(to));
            each(*otherwise);
        }
        End::Call(call) => call.then.into_iter().for_each(each),
        End::Return | End::Unreachable { .. } | End::Refused(_) => {}
    }
}

pub fn for_each_operand<'a, 'db>(value: &'a Value<'db>, each: &mut impl FnMut(&'a Operand<'db>)) {
    match value {
        Value::Use(operand)
        | Value::Repeat { item: operand, .. }
        | Value::Cast { from: operand, .. }
        | Value::Not(operand)
        | Value::Negate(operand) => each(operand),
        Value::Binary { left, right, .. } => {
            each(left);
            each(right);
        }
        Value::Aggregate { fields, .. } => fields.iter().for_each(each),
        Value::Address(_) | Value::Len(_) | Value::Discriminant(_) => {}
    }
}
