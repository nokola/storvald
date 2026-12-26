//! A function's steps, one after the other, as Cranelift takes them.
//!
//! Follows `base.rs` of rustc_codegen_cranelift (MIT or Apache-2.0).

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{self, InstBuilder, MemFlagsData, SourceLoc, Type, Value as IrValue, types};
use cranelift_frontend::Switch;
use hir_def::HasModule;
use hir_ty::next_solver::TyKind;
use rinko_player::message;
use rustc_type_ir::inherent::IntoKind;

use super::held::Held;
use super::maker::{Done, Flag, Maker};
use super::pass::{Pass, Passing};
use super::pointer::Pointer;
use super::spot::{Spot, SpotForm};
use crate::refusal::Refusal;
use crate::steps::{BlockId, DropWhat, End, FlagId, Operand, RETURNED, START, Step, StepKind, Steps, Value};
use crate::world::{Instance, TypeLayout, What};

/// The ways through a function: in which order its blocks are made, and which
/// jumps go back.
struct Ways {
    /// Each block that a way leads to, before the ones after it.
    order: Vec<BlockId>,
    /// By `BlockId`: how many jumps lead there.
    jumps_to: Vec<u32>,
    /// From, to: where a loop starts over.
    back: Vec<(BlockId, BlockId)>,
}

impl<'db> Maker<'_, 'db> {
    pub fn body(&mut self, passing: &Passing<'db>) -> Done<()> {
        let steps = self.steps;
        let mut layouts: Vec<TypeLayout<'db>> = Vec::with_capacity(steps.locals.len());
        for local in &steps.locals {
            layouts.push(self.layout(local.ty)?);
        }
        let mut in_memory: Vec<bool> = self.locals_in_memory(&layouts)?;
        self.find_cleanups(&layouts, &mut in_memory)?;
        self.span = Default::default();

        let entry: ir::Block = self.bcx.create_block();
        self.bcx.append_block_params_for_function_params(entry);
        self.bcx.switch_to_block(entry);
        self.bcx.seal_block(entry);
        self.enter(passing, entry, layouts, &in_memory)?;
        self.settle_cleanups()?;

        let ways: Ways = ways(steps.blocks.len(), |block| next_blocks(&steps.block(block).end));
        self.blocks = steps.blocks.iter().map(|_| self.bcx.create_block()).collect();
        self.blocks[self.first_rare..].iter().for_each(|block| self.bcx.set_cold_block(*block));
        self.load_stop_byte(&ways);
        self.is_reached = vec![false; steps.blocks.len()];
        self.run_before_main();
        self.go_to(START);
        let mut left: Vec<u32> = ways.jumps_to.clone();
        self.jump_made(START, &mut left);
        let mut is_done: Vec<bool> = vec![false; steps.blocks.len()];
        let mut order: Vec<BlockId> = ways.order.clone();
        while !order.is_empty() {
            for id in std::mem::take(&mut order) {
                if self.is_reached[id.0 as usize] {
                    self.block(id, &ways, passing)?;
                } else if self.can_be_reached(id, &is_done) {
                    order.push(id);
                    continue;
                }
                is_done[id.0 as usize] = true;
                next_blocks(&steps.block(id).end).into_iter().for_each(|next| self.jump_made(next, &mut left));
            }
        }
        Ok(())
    }

    fn block(&mut self, id: BlockId, ways: &Ways, passing: &Passing<'db>) -> Done<()> {
        let block = self.steps.block(id);
        self.bcx.switch_to_block(self.blocks[id.0 as usize]);
        self.is_rare = id.0 as usize >= self.first_rare;
        for step in &block.steps {
            self.at(step.span);
            self.at_panic(step.at_panic)?;
            self.step(step)?;
        }
        self.at(block.end_span);
        self.at_panic(block.end_at_panic)?;
        if ways.back.iter().any(|(from, _)| *from == id) {
            self.stop_when_asked()?;
        }
        self.end(&block.end, &passing.returns.1)
    }

    /// Whether something may still jump to a block that nothing has jumped to so
    /// far. If not, no way leads there for these types: `if T::IS_ZST`.
    ///
    /// Needed because a loop with two ways into it has a block that comes before
    /// the only one that jumps to it.
    fn can_be_reached(&self, id: BlockId, is_done: &[bool]) -> bool {
        let mut is_seen: Vec<bool> = is_done.to_vec();
        let mut open: Vec<BlockId> = (0..is_done.len()).filter(|at| self.is_reached[*at] && !is_done[*at]).map(|at| BlockId(at as u32)).collect();
        while let Some(at) = open.pop() {
            if at == id {
                return true;
            }
            if !std::mem::replace(&mut is_seen[at.0 as usize], true) {
                open.extend(next_blocks(&self.steps.block(at).end));
            }
        }
        false
    }

    /// Cranelift needs to know when it has seen every way into a block. The
    /// sooner, the less it has to guess about what each variable holds.
    fn jump_made(&mut self, to: BlockId, left: &mut [u32]) {
        let left: &mut u32 = &mut left[to.0 as usize];
        *left -= 1;
        if *left == 0 {
            self.bcx.seal_block(self.blocks[to.0 as usize]);
        }
    }

    fn at(&mut self, span: crate::steps::Span) {
        self.span = span;
        let source: SourceLoc = self.source_of(span);
        self.bcx.set_srcloc(source);
    }

    /// Puts the parameters into their locals, and makes the other locals.
    fn enter(&mut self, passing: &Passing<'db>, entry: ir::Block, layouts: Vec<TypeLayout<'db>>, in_memory: &[bool]) -> Done<()> {
        let (values, returns_to) = self.take_params(passing, entry)?;
        let is_init: bool = matches!(self.instance.what, What::Const(_) | What::Static(_) | What::Promoted { .. });
        let mut values = values.into_iter();
        let param_count: usize = self.steps.param_count;
        // A closure's own steps have its parameters one by one.
        let has_tuple: bool = passing.has_spread_tuple && !matches!(self.instance.what, What::Closure(_));
        for (index, of) in layouts.into_iter().enumerate() {
            let is_param: bool = (1..=param_count).contains(&index);
            let spot: Spot<'db> = match (index, returns_to) {
                (0, Some(to)) => Spot::at(to, of),
                // A constant's code writes the value where its parameter says.
                (0, None) if is_init => {
                    let to: Held<'db> = values.next().ok_or_else(|| self.refuse("a constant without a place to be"))?;
                    let to: IrValue = self.one(&to)?;
                    Spot::at(Pointer::new(to), of)
                }
                _ if is_param && has_tuple && index == param_count => self.tuple_param(of, in_memory[index], &mut values)?,
                _ if is_param => {
                    let held: Held<'db> = values.next().ok_or_else(|| self.refuse("a function with more parameters than its type"))?;
                    self.param(held, of, in_memory[index])?
                }
                _ => self.new_local(of, in_memory[index])?,
            };
            self.locals.push(spot);
        }
        for id in 0..self.steps.flag_count {
            let flag: Flag = match self.cleanups.flags.get(&FlagId(id as u32)) {
                Some(slot) => Flag::InMemory(*slot),
                None => Flag::InRegister(self.bcx.declare_var(types::I8)),
            };
            self.flags.push(flag);
            self.set_flag(FlagId(id as u32), false);
        }
        Ok(())
    }

    fn set_flag(&mut self, flag: FlagId, to: bool) {
        let value: IrValue = self.bool(to);
        match self.flags[flag.0 as usize] {
            Flag::InRegister(variable) => self.bcx.def_var(variable, value),
            Flag::InMemory(slot) => Pointer::stack(slot).store(self, value),
        }
    }

    fn flag(&mut self, flag: FlagId) -> IrValue {
        match self.flags[flag.0 as usize] {
            Flag::InRegister(variable) => self.bcx.use_var(variable),
            Flag::InMemory(slot) => Pointer::stack(slot).load(self, types::I8),
        }
    }

    fn param(&mut self, held: Held<'db>, of: TypeLayout<'db>, is_in_memory: bool) -> Done<Spot<'db>> {
        use super::held::Form;
        // What the caller has in memory for this function is its own.
        match held.form {
            Form::At(at) => return Ok(Spot::at(at, of)),
            Form::AtWide(at, extra) => return Ok(Spot { form: SpotForm::AtWide(at, extra), of, variant: None }),
            _ => {}
        }
        let spot: Spot<'db> = self.new_local(of, is_in_memory)?;
        self.store(&spot, &held)?;
        Ok(spot)
    }

    fn tuple_param(&mut self, of: TypeLayout<'db>, is_in_memory: bool, values: &mut impl Iterator<Item = Held<'db>>) -> Done<Spot<'db>> {
        let TyKind::Tuple(items) = of.ty.kind() else { return Err(self.refuse_type("the arguments of a closure as", &of)) };
        let count: usize = items.as_slice().len();
        let space: Pointer = self.stack_space(of.size_bytes(), of.align_bytes())?;
        for field in 0..count {
            let held: Held<'db> = values.next().ok_or_else(|| self.refuse("a function with more parameters than its type"))?;
            let to: Pointer = space.plus(self, of.field_offset_bytes(field as u32));
            self.write(to, &held)?;
        }
        if is_in_memory || of.has_no_bytes() {
            return Ok(Spot::at(space, of));
        }
        let held: Held<'db> = self.in_registers(Held::at(space, of.clone()));
        let spot: Spot<'db> = self.new_local(of, false)?;
        self.store(&spot, &held)?;
        Ok(spot)
    }

    /// Before `main` or a test: has the player call what a system runs before `main`.
    /// The player does it once.
    fn run_before_main(&mut self) {
        let What::Main(id) = self.instance.what else { return };
        let before: Instance<'db> = Instance::whole(What::BeforeMain(id.krate(self.world.db)));
        self.links.need(before);
        let function: IrValue = self.address_of_name(message::Target::Function(self.world.name(&before)));
        self.call_foreign("rinko_before_main", &[], &[function]);
    }

    // ---- loops that never end

    fn load_stop_byte(&mut self, ways: &Ways) {
        if !ways.back.is_empty() && self.target.options.has_stop_checks && self.has_live_steps() {
            self.stop_byte = Some(self.address_of_name(message::Target::ForeignStatic("rinko_stop".into())));
        }
    }

    /// Before a loop starts over: calls the player when it asked the program
    /// to stop. That call may come back, and the loop goes on.
    fn stop_when_asked(&mut self) -> Done<()> {
        let Some(byte) = self.stop_byte else { return Ok(()) };
        let asked: IrValue = self.bcx.ins().load(types::I8, MemFlagsData::trusted().with_can_move(false), byte, 0);
        let rare: ir::Block = self.bcx.create_block();
        let next: ir::Block = self.new_block();
        self.bcx.ins().brif(asked, rare, &[], next, &[]);
        self.bcx.set_cold_block(rare);
        self.bcx.seal_block(rare);
        self.bcx.switch_to_block(rare);
        self.put_cleanups_together()?;
        self.call_foreign("rinko_stopped", &[], &[]);
        self.bcx.ins().jump(next, &[]);
        self.bcx.seal_block(next);
        self.bcx.switch_to_block(next);
        Ok(())
    }

    // ---- steps

    fn step(&mut self, step: &Step<'db>) -> Done<()> {
        match &step.kind {
            StepKind::SetFlag { flag, to } => {
                self.set_flag(*flag, *to);
                Ok(())
            }
            StepKind::Set { to, value } => {
                let to: Spot<'db> = self.spot(to)?;
                self.set(&to, value)
            }
            StepKind::Intrinsic(call) => match self.call_in_place(call)? {
                false => Ok(()),
                true => Err(self.refuse("a step that nothing comes after")),
            },
        }
    }

    fn set(&mut self, to: &Spot<'db>, value: &Value<'db>) -> Done<()> {
        let held: Held<'db> = match value {
            Value::Use(from) => self.operand(from)?,
            Value::Repeat { item, count } => return self.repeat(to, item, *count),
            Value::Address(place) => {
                let spot: Spot<'db> = self.spot(place)?;
                self.address_of(&spot, to.of.clone())?
            }
            Value::Len(place) => {
                let spot: Spot<'db> = self.spot(place)?;
                let (_, count, _) = self.items(&spot)?;
                Held::one(count, self.usize_layout()?)
            }
            Value::Cast { how, from, to } => self.cast(*how, from, *to)?,
            Value::Binary { op, left, right } => self.binary(*op, left, right)?,
            Value::Not(from) => self.not(from)?,
            Value::Negate(from) => self.negated(from)?,
            Value::Discriminant(place) => {
                let spot: Spot<'db> = self.spot(place)?;
                let held: Held<'db> = self.read(&spot);
                self.discriminant_of(&held)?
            }
            Value::Aggregate { of, fields } => return self.aggregate(to, of, fields),
        };
        self.store(to, &held)
    }

    fn repeat(&mut self, to: &Spot<'db>, item: &Operand<'db>, count: hir_ty::next_solver::Const<'db>) -> Done<()> {
        /// Up to here each item is written by an instruction of its own.
        const WRITTEN_OUT: u64 = 8;
        let count: u64 = self.world.usize_of(count).map_err(|why| self.at_span(why))?;
        let held: Held<'db> = self.operand(item)?;
        let size: u64 = held.of.size_bytes();
        let start: Pointer = to.pointer().ok_or_else(|| self.refuse_type("an array in registers", &to.of))?;
        if size == 0 || count == 0 {
            return Ok(());
        }
        if count <= WRITTEN_OUT {
            for index in 0..count {
                let to: Pointer = start.plus(self, index * size);
                self.write(to, &held)?;
            }
            return Ok(());
        }
        if let Some(byte) = self.same_byte(item, &held)? {
            let address: IrValue = start.address(self);
            let count: IrValue = self.usize(count * size);
            let byte: IrValue = self.bcx.ins().uextend(types::I32, byte);
            let pointer: Type = self.pointer();
            self.call_foreign("memset", &[pointer], &[address, byte, count]);
            return Ok(());
        }
        let address: IrValue = start.address(self);
        let end: IrValue = self.bcx.ins().iadd_imm_s(address, (count * size) as i64);
        let next: ir::Block = self.new_block();
        let after: ir::Block = self.new_block();
        let pointer: Type = self.pointer();
        let at: IrValue = self.bcx.append_block_param(next, pointer);
        self.bcx.ins().jump(next, &[address.into()]);
        self.bcx.switch_to_block(next);
        self.write(Pointer::new(at), &held)?;
        let up: IrValue = self.bcx.ins().iadd_imm_s(at, size as i64);
        let is_over: IrValue = self.bcx.ins().icmp(IntCC::Equal, up, end);
        self.bcx.ins().brif(is_over, after, &[], next, &[up.into()]);
        self.bcx.seal_block(next);
        self.bcx.seal_block(after);
        self.bcx.switch_to_block(after);
        Ok(())
    }

    /// The byte that the whole value is made of, when it is one: `[0u64; 99]`
    /// is a job for `memset`.
    fn same_byte(&mut self, item: &Operand<'db>, held: &Held<'db>) -> Done<Option<IrValue>> {
        if held.of.size_bytes() == 1 && self.shape(&held.of) != super::shape::Shape::Memory {
            return self.one(held).map(Some);
        }
        Ok(match item {
            Operand::Constant(crate::steps::Constant::Bits { bits: 0, .. }) => Some(self.bcx.ins().iconst(types::I8, 0)),
            _ => None,
        })
    }

    // ---- ends

    pub fn go_to(&mut self, block: BlockId) {
        let block: ir::Block = self.way_to(block);
        self.bcx.ins().jump(block, &[]);
    }

    /// The block to jump to. Only one that something jumps to is made.
    fn way_to(&mut self, block: BlockId) -> ir::Block {
        self.is_reached[block.0 as usize] = true;
        self.blocks[block.0 as usize]
    }

    fn end(&mut self, end: &End<'db>, returns: &Pass) -> Done<()> {
        match end {
            End::Goto(next) => self.go_to(*next),
            End::Return => {
                let returned: Spot<'db> = self.local(RETURNED).clone();
                self.return_now(&returned, returns)?;
            }
            End::Unreachable { why: Some(why) } => self.stop_here(why)?,
            End::Unreachable { why: None } => self.trap(),
            End::Refused(why) => return Err(Refusal::clone(why)),
            End::Switch { value, targets, otherwise } => self.switch(value, targets, *otherwise)?,
            End::Drop { place, what, flag, then } => {
                let next: ir::Block = self.way_to(*then);
                if let Some(flag) = flag {
                    let is_there: IrValue = self.flag(*flag);
                    let drop: ir::Block = self.new_block();
                    self.bcx.ins().brif(is_there, drop, &[], next, &[]);
                    self.bcx.seal_block(drop);
                    self.bcx.switch_to_block(drop);
                }
                match what {
                    DropWhat::All => {
                        let spot: Spot<'db> = self.spot_to_drop(place)?;
                        self.drop_spot(&spot)?;
                    }
                    DropWhat::BoxMemory => {
                        let spot: Spot<'db> = self.spot(place)?;
                        self.free_box(&spot)?;
                    }
                }
                self.bcx.ins().jump(next, &[]);
            }
            End::Call(call) => self.call(call)?,
        }
        Ok(())
    }

    fn is_in_span(&mut self, value: IrValue, span: &NumberSpan) -> IrValue {
        let ty: Type = self.type_of(value);
        let first: IrValue = self.int(ty, span.first);
        if span.count == 1 {
            return self.bcx.ins().icmp(IntCC::Equal, value, first);
        }
        let from_first: IrValue = self.bcx.ins().isub(value, first);
        let count: IrValue = self.int(ty, span.count);
        self.bcx.ins().icmp(IntCC::UnsignedLessThan, from_first, count)
    }

    fn switch(&mut self, value: &Operand<'db>, targets: &[(u128, BlockId)], otherwise: BlockId) -> Done<()> {
        let held: Held<'db> = self.operand(value)?;
        let value: IrValue = self.one(&held)?;
        let ty: Type = self.type_of(value);
        let mask: u128 = u128::MAX >> (128 - ty.bits());
        if let Some(known) = self.known_number(value) {
            let then: Option<BlockId> = targets.iter().find(|(bits, _)| bits & mask == known).map(|(_, then)| *then);
            self.go_to(then.unwrap_or(otherwise));
            return Ok(());
        }
        let block = |make: &mut Self, id: BlockId| make.way_to(id);
        let is_bool: bool = held.of.ty.is_bool();
        match targets {
            [] => self.go_to(otherwise),
            // A `bool` has no third value.
            [(0, no), (1, yes)] | [(1, yes), (0, no)] if is_bool => {
                let (no, yes): (ir::Block, ir::Block) = (block(self, *no), block(self, *yes));
                self.bcx.ins().brif(value, yes, &[], no, &[]);
            }
            [(0, zero)] if ty != types::I128 => {
                let (zero, other): (ir::Block, ir::Block) = (block(self, *zero), block(self, otherwise));
                self.bcx.ins().brif(value, other, &[], zero, &[]);
            }
            [(1, one)] if is_bool => {
                let (one, other): (ir::Block, ir::Block) = (block(self, *one), block(self, otherwise));
                self.bcx.ins().brif(value, one, &[], other, &[]);
            }
            [(bits, then)] => {
                let wanted: IrValue = self.int(ty, *bits);
                let is_it: IrValue = self.bcx.ins().icmp(IntCC::Equal, value, wanted);
                let (then, other): (ir::Block, ir::Block) = (block(self, *then), block(self, otherwise));
                self.bcx.ins().brif(is_it, then, &[], other, &[]);
            }
            _ if let Some(spans) = few_spans(targets, mask) && ty != types::I128 => {
                let other: ir::Block = block(self, otherwise);
                for span in spans {
                    let is_it: IrValue = self.is_in_span(value, &span);
                    let (then, next): (ir::Block, ir::Block) = (block(self, span.then), self.new_block());
                    self.bcx.ins().brif(is_it, then, &[], next, &[]);
                    self.bcx.switch_to_block(next);
                    self.bcx.seal_block(next);
                }
                self.bcx.ins().jump(other, &[]);
            }
            _ => {
                let mut switch = Switch::new();
                let mut seen: Vec<u128> = Vec::with_capacity(targets.len());
                for (bits, then) in targets {
                    let bits: u128 = bits & mask;
                    if !seen.contains(&bits) {
                        seen.push(bits);
                        switch.set_entry(bits, block(self, *then));
                    }
                }
                let other: ir::Block = block(self, otherwise);
                switch.emit(&mut self.bcx, value, other);
            }
        }
        Ok(())
    }

    /// Whether any of its steps is of one of the project's own crates.
    fn has_live_steps(&self) -> bool {
        let is_live = |instance: &Instance<'db>| instance.what.body().is_some() && self.world.crate_of(instance).is_some_and(|krate| self.world.is_live(krate));
        is_live(&self.instance) || self.steps.copied.iter().any(|copied| is_live(&copied.instance))
    }
}

/// Whether a way leads from the block back to it.
pub fn is_in_loop(steps: &Steps<'_>, block: BlockId) -> bool {
    let mut waiting: Vec<BlockId> = next_blocks(&steps.block(block).end);
    let mut seen: Vec<bool> = vec![false; steps.blocks.len()];
    while let Some(next) = waiting.pop() {
        if next == block {
            return true;
        }
        if !std::mem::replace(&mut seen[next.0 as usize], true) {
            waiting.extend(next_blocks(&steps.block(next).end));
        }
    }
    false
}

fn next_blocks(end: &End<'_>) -> Vec<BlockId> {
    match end {
        End::Goto(next) => vec![*next],
        End::Return | End::Unreachable { .. } | End::Refused(_) => Vec::new(),
        End::Switch { targets, otherwise, .. } => targets.iter().map(|(_, next)| *next).chain([*otherwise]).collect(),
        End::Drop { then, .. } => vec![*then],
        End::Call(call) => call.then.into_iter().collect(),
    }
}

fn ways(count: usize, next: impl Fn(BlockId) -> Vec<BlockId>) -> Ways {
    #[derive(Clone, Copy, PartialEq)]
    enum Seen {
        No,
        /// On the way that is walked now.
        Here,
        Done,
    }
    let mut seen: Vec<Seen> = vec![Seen::No; count];
    let mut jumps_to: Vec<u32> = vec![0; count];
    let mut order: Vec<BlockId> = Vec::with_capacity(count);
    let mut back: Vec<(BlockId, BlockId)> = Vec::new();
    // Each block on the way, with the blocks after it that are still to walk.
    let mut way: Vec<(BlockId, Vec<BlockId>)> = vec![(START, next(START))];
    seen[START.0 as usize] = Seen::Here;
    jumps_to[START.0 as usize] = 1;
    while let Some((block, left)) = way.last_mut() {
        let block: BlockId = *block;
        let Some(to) = left.pop() else {
            seen[block.0 as usize] = Seen::Done;
            order.push(block);
            way.pop();
            continue;
        };
        jumps_to[to.0 as usize] += 1;
        match seen[to.0 as usize] {
            Seen::Here => back.push((block, to)),
            Seen::Done => {}
            Seen::No => {
                seen[to.0 as usize] = Seen::Here;
                way.push((to, next(to)));
            }
        }
    }
    order.reverse();
    Ways { order, jumps_to, back }
}

/// Numbers one after the other that all lead to one block.
struct NumberSpan {
    first: u128,
    count: u128,
    then: BlockId,
}

/// A jump by a table costs more than so many questions.
const SPANS_AT_MOST: usize = 4;

/// `None`: there are more.
fn few_spans(targets: &[(u128, BlockId)], mask: u128) -> Option<Vec<NumberSpan>> {
    let mut sorted: Vec<(u128, BlockId)> = targets.iter().map(|(bits, then)| (bits & mask, *then)).collect();
    // Of two that ask for the same number the first one counts.
    sorted.sort_by_key(|(bits, _)| *bits);
    sorted.dedup_by_key(|(bits, _)| *bits);
    let mut spans: Vec<NumberSpan> = Vec::new();
    for (bits, then) in sorted {
        match spans.last_mut() {
            Some(last) if last.then == then && last.first + last.count == bits => last.count += 1,
            _ => spans.push(NumberSpan { first: bits, count: 1, then }),
        }
    }
    (spans.len() <= SPANS_AT_MOST).then_some(spans)
}
