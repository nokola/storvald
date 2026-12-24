//! A function's steps for one use of it: with real types where its parameters
//! are named, with each call where it really goes, and without the ways that
//! these types never take (`if size_of::<T>() == 0`).

use hir_def::FunctionId;
use hir_ty::next_solver::{ConstKind, GenericArgs, Ty, TyKind};
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::IntoKind;

use super::types::{is_number, low_bytes, type_of_operand, type_of_place};
use super::{Shortener, visit};
use crate::code::{calculated, cast_number};
use crate::refusal::Refusal;
use crate::steps::*;
use crate::world::{Instance, Resolved, What, World};

pub(super) type Done<T> = Result<T, Refusal>;

pub(super) struct Filler<'a, 'db> {
    pub world: &'a World<'db>,
    shorten: &'a Shortener<'a, 'db>,
    instance: Instance<'db>,
    /// What the type parameters in `from` stand for.
    args: GenericArgs<'db>,
    from: &'a Steps<'db>,
    /// With the types of those that something named so far.
    pub locals: Vec<Local<'db>>,
    is_filled: Vec<bool>,
    types: FxHashMap<Ty<'db>, Ty<'db>>,
    /// Locals that one step sets.
    is_set_once: Vec<bool>,
    /// Those of them whose number is known.
    numbers: FxHashMap<LocalId, Constant<'db>>,
    cleanups: Vec<Cleanup<'db>>,
    /// Each list of `from` with its place in `cleanups`.
    cleanup_ids: FxHashMap<CleanupId, Option<CleanupId>>,
}

/// `args`: what the type parameters in `from` stand for.
pub(super) fn filled<'db>(shorten: &Shortener<'_, 'db>, instance: Instance<'db>, from: &Steps<'db>, args: GenericArgs<'db>) -> Done<Steps<'db>> {
    let world: &World<'db> = shorten.world;
    let mut fill = Filler {
        world,
        shorten,
        instance,
        args,
        from,
        locals: from.locals.iter().map(|local| Local { ty: world.interner().default_types().types.unit, name: local.name.clone() }).collect(),
        is_filled: vec![false; from.locals.len()],
        types: FxHashMap::default(),
        is_set_once: set_once(from),
        numbers: FxHashMap::default(),
        cleanups: Vec::new(),
        cleanup_ids: FxHashMap::default(),
    };
    for id in 0..=from.param_count as u32 {
        fill.local(LocalId(id))?;
    }
    let nothing = || Block { steps: Vec::new(), end: End::Unreachable { why: None }, end_span: Span::default(), end_at_panic: None };
    let mut blocks: Vec<Block<'db>> = (0..from.blocks.len()).map(|_| nothing()).collect();
    let mut is_seen: Vec<bool> = vec![false; from.blocks.len()];
    is_seen[START.0 as usize] = true;
    // What sets a local comes before what reads it: every way there leads
    // through it.
    let mut left: Vec<BlockId> = vec![START];
    while let Some(id) = left.pop() {
        let mut block: Block<'db> = nothing();
        if let Err(why) = fill.block(from.block(id), &mut block) {
            block.end = End::Refused(Box::new(why));
        }
        visit::targets(&mut block.end, |to| {
            if !std::mem::replace(&mut is_seen[to.0 as usize], true) {
                left.push(*to);
            }
        });
        blocks[id.0 as usize] = block;
    }
    let Filler { locals, cleanups, .. } = fill;
    Ok(Steps { locals, param_count: from.param_count, blocks, flag_count: from.flag_count, closures: Vec::new(), cleanups, scopes: Vec::new() })
}

fn set_once(steps: &Steps<'_>) -> Vec<bool> {
    let mut writes: Vec<u32> = vec![0; steps.locals.len()];
    let mut note = |place: &Place<'_>, by: u32| {
        if visit::is_in_local(place) {
            writes[place.local.0 as usize] += by;
        }
    };
    /// More than one.
    const BORROWED: u32 = 2;
    for block in &steps.blocks {
        for step in &block.steps {
            match &step.kind {
                StepKind::Set { to, value } => {
                    note(to, 1);
                    if let Value::Address(place) = value {
                        note(place, BORROWED);
                    }
                }
                StepKind::Intrinsic(call) => note(&call.to, 1),
                StepKind::SetFlag { .. } => {}
            }
        }
        match &block.end {
            End::Call(call) => note(&call.to, 1),
            End::Drop { place, .. } => note(place, BORROWED),
            _ => {}
        }
    }
    writes[1..=steps.param_count].fill(BORROWED);
    writes.into_iter().map(|count| count == 1).collect()
}

fn refusal_at(why: Refusal, span: Span) -> Refusal {
    match why.span == Span::default() {
        true => Refusal { span, ..why },
        false => why,
    }
}

impl<'db> Filler<'_, 'db> {
    fn block(&mut self, from: &Block<'db>, to: &mut Block<'db>) -> Done<()> {
        for step in &from.steps {
            self.step(step, to).map_err(|why| refusal_at(why, step.span))?;
        }
        to.end_span = from.end_span;
        to.end_at_panic = self.cleanup(from.end_at_panic)?;
        self.end(&from.end, to).map_err(|why| refusal_at(why, from.end_span))
    }

    fn step(&mut self, step: &Step<'db>, block: &mut Block<'db>) -> Done<()> {
        let at_panic: Option<CleanupId> = self.cleanup(step.at_panic)?;
        let kind: StepKind<'db> = match &step.kind {
            StepKind::SetFlag { flag, to } => StepKind::SetFlag { flag: *flag, to: *to },
            StepKind::Set { to, value } => {
                let to: Place<'db> = self.place(to)?;
                let value: Value<'db> = self.value(value)?;
                if let Value::Use(Operand::Constant(Constant::Named(named))) = &value
                    && let Some(parts) = self.shorten.parts_of(named)
                {
                    for (path, value) in parts {
                        let to = Place { local: to.local, path: to.path.iter().chain(&path).copied().collect() };
                        block.steps.push(Step { kind: StepKind::Set { to, value }, span: step.span, at_panic });
                    }
                    return Ok(());
                }
                self.note_number(&to, &value);
                StepKind::Set { to, value }
            }
            StepKind::Intrinsic(_) => return Err(Refusal::anywhere("steps that are shortened already")),
        };
        block.steps.push(Step { kind, span: step.span, at_panic });
        Ok(())
    }

    /// Remembers what a local that nothing sets again is.
    pub fn note_number(&mut self, to: &Place<'db>, value: &Value<'db>) {
        if to.path.is_empty()
            && self.is_set_once[to.local.0 as usize]
            && let Value::Use(Operand::Constant(number @ Constant::Bits { .. })) = value
        {
            self.numbers.insert(to.local, number.clone());
        }
    }

    // ---- types, places, operands

    pub fn ty(&mut self, ty: Ty<'db>) -> Done<Ty<'db>> {
        if let Some(known) = self.types.get(&ty) {
            return Ok(*known);
        }
        let found: Ty<'db> = self.world.fill(ty, self.args)?;
        self.types.insert(ty, found);
        Ok(found)
    }

    fn local(&mut self, id: LocalId) -> Done<()> {
        let index: usize = id.0 as usize;
        if !self.is_filled[index] {
            self.locals[index].ty = self.ty(self.from.locals[index].ty)?;
            self.is_filled[index] = true;
        }
        Ok(())
    }

    fn place(&mut self, place: &Place<'db>) -> Done<Place<'db>> {
        self.local(place.local)?;
        let mut place: Place<'db> = place.clone();
        for part in &mut place.path {
            match part {
                Part::As(ty) => *ty = self.ty(*ty)?,
                Part::Index(local) => self.local(*local)?,
                _ => {}
            }
        }
        Ok(place)
    }

    fn operand(&mut self, operand: &Operand<'db>) -> Done<Operand<'db>> {
        Ok(match operand {
            Operand::Copy(place) | Operand::Move(place) if let Some(number) = self.number_of(place) => Operand::Constant(number),
            Operand::Copy(place) => Operand::Copy(self.place(place)?),
            Operand::Move(place) => Operand::Move(self.place(place)?),
            Operand::Constant(constant) => Operand::Constant(self.constant(constant)?),
        })
    }

    fn number_of(&self, place: &Place<'db>) -> Option<Constant<'db>> {
        place.path.is_empty().then(|| self.numbers.get(&place.local).cloned())?
    }

    fn constant(&mut self, constant: &Constant<'db>) -> Done<Constant<'db>> {
        Ok(match constant {
            Constant::Bits { bits, ty } => Constant::Bits { bits: *bits, ty: self.ty(*ty)? },
            Constant::NoBytes(ty) => Constant::NoBytes(self.ty(*ty)?),
            Constant::Static { id, ty } => Constant::Static { id: *id, ty: self.ty(*ty)? },
            Constant::Str(_) | Constant::Bytes(_) | Constant::CStr(_) | Constant::PromotedOf { .. } => constant.clone(),
            Constant::Promoted { index, ty } => {
                let of = self.instance.what.body().ok_or_else(|| Refusal::anywhere("a borrowed constant without a function"))?;
                Constant::PromotedOf { instance: Box::new(Instance::new(What::Promoted { of, index: *index }, self.args)), ty: self.ty(*ty)? }
            }
            Constant::Param { value, ty } => {
                let ty: Ty<'db> = self.ty(*ty)?;
                let value = self.world.fill(*value, self.args)?;
                match value.kind() {
                    ConstKind::Value(known) if is_number(ty) && let Some(number) = known.value.inner().try_to_leaf() => Constant::Bits { bits: number.to_bits_unchecked(), ty },
                    _ => Constant::Param { value, ty },
                }
            }
            Constant::Named(named) => {
                let ty: Ty<'db> = self.ty(named.ty)?;
                if self.world.layout(ty)?.has_no_bytes() {
                    return Ok(Constant::NoBytes(ty));
                }
                let args: GenericArgs<'db> = self.world.fill(named.args, self.args)?;
                let found: NamedConst<'db> = self.world.resolve_const(NamedConst { args, ty, ..**named })?;
                match is_number(ty).then(|| self.shorten.number_of(&found)).flatten() {
                    Some(bits) => Constant::Bits { bits, ty },
                    None => Constant::Named(Box::new(found)),
                }
            }
        })
    }

    pub fn size_bytes(&self, ty: Ty<'db>) -> Done<u64> {
        Ok(self.world.layout(ty)?.size_bytes())
    }

    pub fn usize(&self, value: u64) -> Constant<'db> {
        Constant::Bits { bits: u128::from(value), ty: self.world.interner().default_types().types.usize }
    }

    pub fn bool(&self, value: bool) -> Constant<'db> {
        Constant::Bits { bits: u128::from(value), ty: self.world.interner().default_types().types.bool }
    }

    // ---- values

    fn value(&mut self, value: &Value<'db>) -> Done<Value<'db>> {
        let value: Value<'db> = match value {
            Value::Use(from) => Value::Use(self.operand(from)?),
            Value::Repeat { item, count } => Value::Repeat { item: self.operand(item)?, count: self.world.fill(*count, self.args)? },
            Value::Address(place) => Value::Address(self.place(place)?),
            Value::Len(place) => {
                let place: Place<'db> = self.place(place)?;
                match type_of_place(self.world, &self.locals, &place).map(|ty| ty.kind()) {
                    Some(TyKind::Array(_, count)) => Value::Use(Operand::Constant(self.usize(self.world.usize_of(count)?))),
                    _ => Value::Len(place),
                }
            }
            Value::Cast { how, from, to } => Value::Cast { how: *how, from: self.operand(from)?, to: self.ty(*to)? },
            Value::Binary { op, left, right } => Value::Binary { op: *op, left: self.operand(left)?, right: self.operand(right)? },
            Value::Not(from) => Value::Not(self.operand(from)?),
            Value::Negate(from) => Value::Negate(self.operand(from)?),
            Value::Discriminant(place) => Value::Discriminant(self.place(place)?),
            Value::Aggregate { of, fields } => {
                let of: Aggregate<'db> = match of {
                    Aggregate::Array(ty) => Aggregate::Array(self.ty(*ty)?),
                    Aggregate::Tuple(ty) => Aggregate::Tuple(self.ty(*ty)?),
                    Aggregate::Closure(ty) => Aggregate::Closure(self.ty(*ty)?),
                    Aggregate::Adt { variant, ty } => Aggregate::Adt { variant: *variant, ty: self.ty(*ty)? },
                    Aggregate::Union { field, ty } => Aggregate::Union { field: *field, ty: self.ty(*ty)? },
                };
                Value::Aggregate { of, fields: fields.iter().map(|field| self.operand(field)).collect::<Done<_>>()? }
            }
        };
        Ok(match worked_out(self.world, &value) {
            Some(number) => Value::Use(Operand::Constant(number)),
            None => value,
        })
    }

    // ---- ends

    fn end(&mut self, end: &End<'db>, block: &mut Block<'db>) -> Done<()> {
        block.end = match end {
            End::Goto(to) => End::Goto(*to),
            End::Return => End::Return,
            End::Unreachable { why } => End::Unreachable { why: why.clone() },
            End::Refused(why) => End::Refused(why.clone()),
            End::Switch { value, targets, otherwise } => {
                let value: Operand<'db> = self.operand(value)?;
                match known_way(self.world, &value, targets, *otherwise) {
                    Some(to) => End::Goto(to),
                    None => End::Switch { value, targets: targets.clone(), otherwise: *otherwise },
                }
            }
            End::Drop { place, what, flag, then } => {
                let place: Place<'db> = self.place(place)?;
                let has_none: bool = *what == DropWhat::All && type_of_place(self.world, &self.locals, &place).is_some_and(|ty| !self.world.needs_drop(ty));
                match has_none {
                    true => End::Goto(*then),
                    false => End::Drop { place, what: *what, flag: *flag, then: *then },
                }
            }
            End::Call(call) => return self.call(call, block),
        };
        Ok(())
    }

    fn call(&mut self, call: &Call<'db>, block: &mut Block<'db>) -> Done<()> {
        let args: Vec<Operand<'db>> = call.args.iter().map(|arg| self.operand(arg)).collect::<Done<_>>()?;
        let to: Place<'db> = self.place(&call.to)?;
        match &call.what {
            Callee::Function { id, args: types } => {
                let types: GenericArgs<'db> = self.world.fill(*types, self.args)?;
                self.call_of(*id, types, args, to, call.then, block)
            }
            Callee::Pointer(pointer) => {
                block.end = End::Call(Call { what: Callee::Pointer(self.operand(pointer)?), args, to, then: call.then });
                Ok(())
            }
            Callee::Known(_) => Err(Refusal::anywhere("steps that are shortened already")),
        }
    }

    pub fn call_of(&mut self, id: FunctionId, types: GenericArgs<'db>, args: Vec<Operand<'db>>, to: Place<'db>, then: Option<BlockId>, block: &mut Block<'db>) -> Done<()> {
        let resolved: Resolved<'db> = self.world.resolve(id, types)?;
        let call = |resolved: Resolved<'db>| Call { what: Callee::Known(Box::new(resolved)), args, to, then };
        block.end = match resolved {
            Resolved::Nothing => then.map_or(End::Unreachable { why: None }, End::Goto),
            Resolved::Intrinsic { ref name, instance, .. } => {
                let name: String = name.clone();
                return self.intrinsic(&name, instance, call(resolved), block);
            }
            _ => End::Call(call(resolved)),
        };
        Ok(())
    }

    // ---- what a panic drops

    /// The list without what nobody notices.
    fn cleanup(&mut self, id: Option<CleanupId>) -> Done<Option<CleanupId>> {
        let mut new: Vec<CleanupId> = Vec::new();
        let mut next: Option<CleanupId> = id;
        let mut then: Option<CleanupId> = None;
        while let Some(one) = next {
            if let Some(known) = self.cleanup_ids.get(&one) {
                then = *known;
                break;
            }
            new.push(one);
            next = self.from.cleanups[one.0 as usize].then;
        }
        for one in new.into_iter().rev() {
            let cleanup: &Cleanup<'db> = &self.from.cleanups[one.0 as usize];
            let place: Place<'db> = self.place(&cleanup.place)?;
            // One whose type is not known here is left to machine code.
            if type_of_place(self.world, &self.locals, &place).is_none_or(|ty| self.world.has_effect_when_dropped(ty)) {
                self.cleanups.push(Cleanup { place, then, ..cleanup.clone() });
                then = Some(CleanupId(self.cleanups.len() as u32 - 1));
            }
            self.cleanup_ids.insert(one, then);
        }
        Ok(then)
    }
}

/// The value as a number, when all that it is made of is known.
pub(super) fn worked_out<'db>(world: &World<'db>, value: &Value<'db>) -> Option<Constant<'db>> {
    let number = |operand: &Operand<'db>| match operand {
        Operand::Constant(Constant::Bits { bits, ty }) if is_number(*ty) => {
            let size: u64 = world.layout(*ty).ok()?.size_bytes();
            Some((low_bytes(*bits, size), *ty, size))
        }
        _ => None,
    };
    match value {
        Value::Binary { op, left, right } => {
            let ((left, ty, size), (right, ..)) = (number(left)?, number(right)?);
            let bits: u128 = calculated(*op, left, right, size, ty)?;
            let is_answer: bool = matches!(op, BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge);
            Some(Constant::Bits { bits, ty: if is_answer { world.interner().default_types().types.bool } else { ty } })
        }
        Value::Not(from) => {
            let (bits, ty, size) = number(from)?;
            Some(match ty.kind() {
                TyKind::Bool => Constant::Bits { bits: bits ^ 1, ty },
                TyKind::Int(_) | TyKind::Uint(_) => Constant::Bits { bits: low_bytes(!bits, size), ty },
                _ => return None,
            })
        }
        Value::Cast { how: Cast::Number, from, to } if is_number(*to) => {
            let (bits, ty, _) = number(from)?;
            Some(Constant::Bits { bits: cast_number(bits, ty, *to, world.layout(*to).ok()?.size_bytes())?, ty: *to })
        }
        _ => None,
    }
}

/// Where a switch goes when its value is known.
pub(super) fn known_way<'db>(world: &World<'db>, value: &Operand<'db>, targets: &[(u128, BlockId)], otherwise: BlockId) -> Option<BlockId> {
    let Operand::Constant(Constant::Bits { bits, ty }) = value else { return None };
    let size: u64 = world.layout(*ty).ok()?.size_bytes();
    let bits: u128 = low_bytes(*bits, size);
    Some(targets.iter().find(|(one, _)| low_bytes(*one, size) == bits).map_or(otherwise, |(_, to)| *to))
}

impl<'db> Filler<'_, 'db> {
    pub fn type_of(&self, operand: &Operand<'db>) -> Option<Ty<'db>> {
        type_of_operand(self.world, &self.locals, operand)
    }
}
