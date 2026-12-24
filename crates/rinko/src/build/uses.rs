//! Finds a value that is used after it moved, or before anyone set it, and one
//! that is moved out from behind a reference.
//!
//! Needed because rust-analyzer does not look for these three. The program
//! would read memory that something else has by now, or free it twice, and
//! crash much later. What else rustc's borrow checker finds is left to rustc.
//!
//! Follows `lib.rs` and `diagnostics/conflict_errors.rs` of rustc_borrowck,
//! and `drop_flag_effects.rs` of rustc_mir_dataflow (MIT or Apache-2.0).

use hir_def::{AdtId, VariantId};
use hir_ty::next_solver::{Ty, TyKind};
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::IntoKind;
use smallvec::SmallVec;

use super::check::{is_part_of, locals_of, overlap};
use super::drops::reachable_blocks;
use super::moves::{for_each_operand, for_each_target};
use super::{Builder, Done, Made, OpenBlock};
use crate::refusal::Refusal;
use crate::steps::*;

/// A place that holds nothing at some point: something moved out of it, or it
/// is a variable of `let x;` that nobody has set yet.
struct Hollow<'db> {
    place: Place<'db>,
    is_set_later: bool,
}

/// By `Hollow`, whether it may hold nothing.
type State = SmallVec<[u64; 2]>;

struct Finder<'a, 'db> {
    made: &'a Made<'db>,
    hollows: Vec<Hollow<'db>>,
    of_local: FxHashMap<LocalId, SmallVec<[u32; 2]>>,
}

/// A use of a place that may hold nothing.
struct Misuse<'db> {
    used: Place<'db>,
    hollow: u32,
    block: BlockId,
    /// The step's place in its block. For the block's end: how many steps
    /// there are.
    step: usize,
}

impl<'db> Builder<'db> {
    /// Looks at the steps as they were written, before `drops::settle`: a
    /// scope's end still drops what has moved, and that is no use.
    pub fn refuse_misuse(&mut self, made: &Made<'db>) -> Done<()> {
        if let Some((place, span)) = self.moved_from_behind(made) {
            let what: String = format!("{} is behind a reference, and can't be moved out of it", self.text_of(made, &place));
            return Err(Refusal::mistake(what, span));
        }
        let finder = Finder::new(made);
        let Some(misuse) = finder.find() else { return Ok(()) };
        let span: Span = finder.span_at(misuse.block, misuse.step);
        let used: String = self.text_of(made, &misuse.used);
        let hollow: &Hollow<'db> = &finder.hollows[misuse.hollow as usize];
        if hollow.is_set_later {
            return Err(Refusal::mistake(format!("{used} is used before it has a value"), span));
        }
        let moved: String = self.text_of(made, &hollow.place);
        let again: String = if hollow.place == misuse.used { "is used again".to_owned() } else { format!("{used} is used again") };
        let what: String = match finder.move_before(&misuse) {
            Some(at) if at == span => format!("{moved} was moved here, the time before in this loop"),
            Some(at) if at != Span::default() => format!("{moved} was moved on line {}, and {again}", self.line_of(at)),
            _ => format!("{moved} was moved, and {again}"),
        };
        Err(Refusal::mistake(what, span))
    }

    /// The first value that moves out of what a reference or a pointer points
    /// at, which still has it then, and the place of that move.
    fn moved_from_behind(&self, made: &Made<'db>) -> Option<(Place<'db>, Span)> {
        let mut found: Option<(Place<'db>, Span)> = None;
        for_each_use(made, |operand, span| {
            if let Operand::Move(place) = operand
                && found.is_none()
                && self.is_behind_reference(made, place)
                && !is_constant(made, place.local)
            {
                found = Some((place.clone(), span));
            }
        });
        found
    }

    fn is_behind_reference(&self, made: &Made<'db>, place: &Place<'db>) -> bool {
        place.path.iter().enumerate().any(|(index, part)| {
            let pointer = Place { local: place.local, path: place.path[..index].iter().copied().collect() };
            let ty = || self.types.place(&made.locals, &pointer).map(|ty| self.types.normalize(ty).kind());
            *part == Part::Deref && matches!(ty(), Some(TyKind::Ref(..) | TyKind::RawPtr(..)))
        })
    }

    fn line_of(&self, span: Span) -> u32 {
        // Any will do: all of them are in one file. rust-analyzer adds some of
        // its own, which are in none.
        let written = self.store.exprs().map(|(id, _)| id).find(|&id| self.spans.has_place(id));
        written.map_or(0, |id| self.spans.line_of(id, span))
    }

    /// A place as the source names it: `` `self.name` ``.
    fn text_of(&self, made: &Made<'db>, place: &Place<'db>) -> String {
        let captured = made.captures.as_ref().and_then(|captures| self.captured_variable(captures, place));
        let (name, ty, path) = captured.unwrap_or_else(|| {
            let local: &Local<'db> = &made.locals[place.local.0 as usize];
            (local.name.clone(), local.ty, place.path.clone())
        });
        let Some(mut text) = name else { return "this value".to_owned() };
        // `*boxed`, where nothing follows.
        let derefs: usize = path.iter().rev().take_while(|part| **part == Part::Deref).count();
        for (index, part) in path[..path.len() - derefs].iter().enumerate() {
            let name: Option<String> = match part {
                Part::Field(field) => self.type_at(ty, &path[..index]).and_then(|ty| self.field_name(ty, *field)),
                Part::Deref | Part::As(_) => continue,
                _ => None,
            };
            let Some(name) = name else { return format!("a part of `{text}`") };
            text = format!("{text}.{name}");
        }
        format!("`{}{text}`", "*".repeat(derefs))
    }

    /// The type of a part of a value of type `ty`.
    fn type_at(&self, ty: Ty<'db>, path: &[Part<'db>]) -> Option<Ty<'db>> {
        self.types.place(&[Local { ty, name: None }], &Place { local: LocalId(0), path: path.iter().copied().collect() })
    }

    fn field_name(&self, ty: Ty<'db>, field: u32) -> Option<String> {
        match self.types.normalize(ty).kind() {
            TyKind::Tuple(_) => Some(field.to_string()),
            TyKind::Adt(def, _) => {
                let variant: VariantId = match def.def_id() {
                    AdtId::StructId(id) => id.into(),
                    AdtId::UnionId(id) => id.into(),
                    AdtId::EnumId(_) => return None,
                };
                let name = variant.fields(self.db).fields().iter().nth(field as usize)?.1.name.as_str().to_owned();
                Some(name)
            }
            _ => None,
        }
    }
}

impl<'a, 'db> Finder<'a, 'db> {
    fn new(made: &'a Made<'db>) -> Finder<'a, 'db> {
        let mut finder = Finder { made, hollows: Vec::new(), of_local: FxHashMap::default() };
        for &local in &made.set_later {
            finder.add(Place::of(local), true);
        }
        for_each_use(made, |operand, _| {
            if let Operand::Move(place) = operand
                && finder.can_be_named(place.local)
                && finder.index_of(place).is_none()
            {
                finder.add(place.clone(), false);
            }
        });
        finder
    }

    /// Nobody can name a local for a value in between, and use it again.
    fn can_be_named(&self, local: LocalId) -> bool {
        (1..=self.made.param_count).contains(&(local.0 as usize)) || self.made.locals[local.0 as usize].name.is_some()
    }

    fn add(&mut self, place: Place<'db>, is_set_later: bool) {
        self.of_local.entry(place.local).or_default().push(self.hollows.len() as u32);
        self.hollows.push(Hollow { place, is_set_later });
    }

    fn of_local(&self, local: LocalId) -> &[u32] {
        self.of_local.get(&local).map_or(&[], |all| all)
    }

    fn index_of(&self, moved: &Place<'db>) -> Option<u32> {
        self.of_local(moved.local).iter().copied().find(|&index| {
            let hollow: &Hollow<'db> = &self.hollows[index as usize];
            !hollow.is_set_later && hollow.place == *moved
        })
    }

    /// The first misuse, in the order in which the blocks run.
    fn find(&self) -> Option<Misuse<'db>> {
        if self.hollows.is_empty() {
            return None;
        }
        let order: Vec<BlockId> = reachable_blocks(&self.made.blocks);
        let mut start: State = SmallVec::from_elem(0, self.hollows.len().div_ceil(64));
        for (index, _) in self.hollows.iter().enumerate().filter(|(_, hollow)| hollow.is_set_later) {
            set_bit(&mut start, index as u32, true);
        }
        let mut at_start: Vec<Option<State>> = vec![None; self.made.blocks.len()];
        at_start[START.0 as usize] = Some(start);
        let mut is_waiting: Vec<bool> = vec![false; self.made.blocks.len()];
        is_waiting[START.0 as usize] = true;
        while is_waiting.contains(&true) {
            for &block in &order {
                if !std::mem::take(&mut is_waiting[block.0 as usize]) {
                    continue;
                }
                let Some(mut state) = at_start[block.0 as usize].clone() else { continue };
                self.pass(block, &mut state, &mut |_, _, _| {});
                for_each_target(self.made.blocks[block.0 as usize].end.as_ref()?, |to| {
                    is_waiting[to.0 as usize] |= join(&mut at_start[to.0 as usize], &state);
                });
            }
        }
        let mut found: Option<Misuse<'db>> = None;
        for block in order {
            let Some(mut state) = at_start[block.0 as usize].clone() else { continue };
            self.pass(block, &mut state, &mut |used, hollow, step| {
                found.get_or_insert_with(|| Misuse { used: used.clone(), hollow, block, step });
            });
            if found.is_some() {
                break;
            }
        }
        found
    }

    /// Goes through a block. Calls `misused` with each used place that may hold
    /// nothing, the `Hollow` that says so, and the step.
    fn pass(&self, block: BlockId, state: &mut State, misused: &mut impl FnMut(&Place<'db>, u32, usize)) {
        let OpenBlock { steps, end, .. } = &self.made.blocks[block.0 as usize];
        for (index, step) in steps.iter().enumerate() {
            let StepKind::Set { to, value } = &step.kind else { continue };
            for_each_operand(value, &mut |operand| self.take(operand, state, &mut |place, hollow| misused(place, hollow, index)));
            if let Value::Address(place) | Value::Len(place) | Value::Discriminant(place) = value {
                self.read(place, state, &mut |place, hollow| misused(place, hollow, index));
            }
            self.set(to, state, &mut |place, hollow| misused(place, hollow, index));
        }
        let misused = &mut |place: &Place<'db>, hollow: u32| misused(place, hollow, steps.len());
        match end {
            Some(End::Switch { value, .. }) => self.take(value, state, misused),
            Some(End::Call(Call { what, args, to, .. })) => {
                if let Callee::Pointer(pointer) = what {
                    self.take(pointer, state, misused);
                }
                args.iter().for_each(|arg| self.take(arg, state, misused));
                self.set(to, state, misused);
            }
            _ => {}
        }
    }

    fn take(&self, operand: &Operand<'db>, state: &mut State, misused: &mut impl FnMut(&Place<'db>, u32)) {
        match operand {
            Operand::Copy(place) => self.read(place, state, misused),
            Operand::Move(place) => {
                self.read(place, state, misused);
                if let Some(index) = self.index_of(place) {
                    set_bit(state, index, true);
                }
            }
            Operand::Constant(_) => {}
        }
    }

    fn read(&self, place: &Place<'db>, state: &State, misused: &mut impl FnMut(&Place<'db>, u32)) {
        for local in locals_of(place) {
            for &index in self.of_local(local) {
                let is_met: bool = local != place.local || overlap(&self.hollows[index as usize].place, place);
                if is_met && has_bit(state, index) {
                    misused(place, index);
                }
            }
        }
    }

    /// A new value for a part of something that has moved is no whole value.
    fn set(&self, to: &Place<'db>, state: &mut State, misused: &mut impl FnMut(&Place<'db>, u32)) {
        for &index in self.of_local(to.local) {
            let hollow: &Place<'db> = &self.hollows[index as usize].place;
            if is_part_of(hollow, to) {
                set_bit(state, index, false);
            } else if is_part_of(to, hollow) && has_bit(state, index) {
                misused(to, index);
            }
        }
    }

    fn span_at(&self, block: BlockId, step: usize) -> Span {
        let block: &OpenBlock<'db> = &self.made.blocks[block.0 as usize];
        block.steps.get(step).map_or(block.end_span, |step| step.span)
    }

    /// Where the place was moved that is used too late: the last time before.
    fn move_before(&self, misuse: &Misuse<'db>) -> Option<Span> {
        let moved: &Place<'db> = &self.hollows[misuse.hollow as usize].place;
        let mut before: Vec<Vec<BlockId>> = vec![Vec::new(); self.made.blocks.len()];
        for (index, block) in self.made.blocks.iter().enumerate() {
            if let Some(end) = &block.end {
                for_each_target(end, |to| before[to.0 as usize].push(BlockId(index as u32)));
            }
        }
        let mut is_seen: Vec<bool> = vec![false; self.made.blocks.len()];
        // A block, and how many of its steps are before the misuse.
        let mut open: Vec<(BlockId, usize)> = vec![(misuse.block, misuse.step)];
        while let Some((block, count)) = open.pop() {
            if let Some(step) = (0..count).rev().find(|&step| self.moves_at(block, step, moved)) {
                return Some(self.span_at(block, step));
            }
            for &from in &before[block.0 as usize] {
                if !std::mem::replace(&mut is_seen[from.0 as usize], true) {
                    open.insert(0, (from, self.made.blocks[from.0 as usize].steps.len() + 1));
                }
            }
        }
        None
    }

    fn moves_at(&self, block: BlockId, step: usize, moved: &Place<'db>) -> bool {
        let block: &OpenBlock<'db> = &self.made.blocks[block.0 as usize];
        let mut is_found: bool = false;
        let mut look = |operand: &Operand<'db>| is_found |= matches!(operand, Operand::Move(place) if place == moved);
        match block.steps.get(step) {
            Some(step) => in_step(step, &mut look),
            None => in_end(block.end.as_ref(), &mut look),
        }
        is_found
    }
}

/// Whether a local only points at a constant's value: `NAMES.1` reads it there,
/// though each use of a constant is a value of its own.
fn is_constant(made: &Made<'_>, local: LocalId) -> bool {
    made.blocks.iter().flat_map(|block| &block.steps).any(|step| match &step.kind {
        StepKind::Set { to, value: Value::Use(Operand::Constant(Constant::Promoted { .. })) } => *to == Place::of(local),
        _ => false,
    })
}

/// Runs `each` on every operand, with the place in the source.
fn for_each_use<'db>(made: &Made<'db>, mut each: impl FnMut(&Operand<'db>, Span)) {
    for block in &made.blocks {
        for step in &block.steps {
            in_step(step, &mut |operand| each(operand, step.span));
        }
        in_end(block.end.as_ref(), &mut |operand| each(operand, block.end_span));
    }
}

fn in_step<'db>(step: &Step<'db>, each: &mut impl FnMut(&Operand<'db>)) {
    if let StepKind::Set { value, .. } = &step.kind {
        for_each_operand(value, &mut |operand| each(operand));
    }
}

fn in_end<'db>(end: Option<&End<'db>>, each: &mut impl FnMut(&Operand<'db>)) {
    match end {
        Some(End::Switch { value, .. }) => each(value),
        Some(End::Call(Call { what, args, .. })) => {
            if let Callee::Pointer(pointer) = what {
                each(pointer);
            }
            args.iter().for_each(each);
        }
        _ => {}
    }
}

fn has_bit(state: &State, index: u32) -> bool {
    state[index as usize / 64] >> (index % 64) & 1 == 1
}

fn set_bit(state: &mut State, index: u32, to: bool) {
    let bit: u64 = 1 << (index % 64);
    let word: &mut u64 = &mut state[index as usize / 64];
    if to { *word |= bit } else { *word &= !bit }
}

/// Adds what is true on another way here. Gives whether that was news.
fn join(known: &mut Option<State>, other: &State) -> bool {
    let Some(known) = known else {
        *known = Some(other.clone());
        return true;
    };
    let mut is_new: bool = false;
    for (mine, other) in known.iter_mut().zip(other) {
        is_new |= *other & !*mine != 0;
        *mine |= *other;
    }
    is_new
}
