//! What is dropped at the end of a statement, an arm or a block, and on every
//! way out of one.
//!
//! Follows `builder/scope.rs` of rustc_mir_build (MIT or Apache-2.0). The ways
//! a panic takes are lists here and not blocks: `Steps::cleanups`.

use hir_def::hir::LabelId;
use rustc_hash::FxHashMap;
use smallvec::SmallVec;

use super::{Adjusted, Builder, Done};
use crate::steps::*;

/// A scope by its place on the stack, the outermost first.
pub type ScopeIndex = usize;

/// A scope by a number that no other one gets, also after it has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ScopeId(pub u32);

pub struct Scopes<'db> {
    open: Vec<Scope>,
    /// Loops, labeled blocks, and first of all the function itself: where
    /// `break`, `continue` and `return` go.
    breakable: Vec<Breakable<'db>>,
    /// Where a condition that is not met goes.
    condition: Option<Condition>,
    /// Where a future that is dropped while it waits goes.
    dropped: Exits,
    /// By `ScopeId`, the scope around it. The outermost one has itself.
    around: Vec<ScopeId>,
    /// `Made::cleanups` by what is in them.
    cleanups: FxHashMap<(LocalId, Option<CleanupId>), CleanupId>,
    /// What a panic would drop here. `None`: not known since the scopes last
    /// changed.
    at_panic: Option<Option<CleanupId>>,
    /// The scope whose end drops the temporaries made now. `None`: nothing
    /// does, they live as long as the program.
    pub temporaries: Option<ScopeIndex>,
    /// The scope whose end drops the variables declared now.
    pub variables: Option<ScopeIndex>,
}

/// From where to where something stays, and what its end drops: the last one
/// first.
pub struct Scope {
    id: ScopeId,
    drops: SmallVec<[LocalId; 2]>,
}

struct Breakable<'db> {
    label: Option<LabelId>,
    is_loop: bool,
    /// Everything in scopes inside this one is dropped on the way out.
    keeps: ScopeIndex,
    /// Where `break`'s value goes.
    to: Place<'db>,
    breaks: Exits,
    continues: Exits,
}

struct Condition {
    keeps: ScopeIndex,
    exits: Exits,
}

/// Ways out of a scope that end at one place, as a tree of drops: two ways
/// share the drops they have in common.
#[derive(Default)]
struct Exits {
    /// A local to drop, and the node to go on with. Node 0, the end, is not in
    /// the list.
    nodes: Vec<(LocalId, u32)>,
    known: FxHashMap<(LocalId, u32), u32>,
    /// A block that leaves, and the first node of its way.
    entries: Vec<(BlockId, u32)>,
}

impl Exits {
    fn node(&mut self, local: LocalId, next: u32) -> u32 {
        *self.known.entry((local, next)).or_insert_with(|| {
            self.nodes.push((local, next));
            self.nodes.len() as u32
        })
    }
}

/// Where a `break` or a `continue` goes.
#[derive(Clone, Copy, Debug)]
pub enum Leave {
    Break(Option<LabelId>),
    Continue(Option<LabelId>),
    Return,
}

impl Scopes<'_> {
    pub fn new() -> Self {
        Scopes {
            open: Vec::new(),
            breakable: Vec::new(),
            condition: None,
            dropped: Exits::default(),
            around: Vec::new(),
            cleanups: FxHashMap::default(),
            at_panic: None,
            temporaries: None,
            variables: None,
        }
    }

    pub fn id(&self, scope: ScopeIndex) -> ScopeId {
        self.open[scope].id
    }

    /// Whether `inner` is `outer`, or a scope inside it.
    pub fn is_inside(&self, mut inner: ScopeId, outer: ScopeId) -> bool {
        // A scope inside another one is always the newer one.
        while inner > outer {
            inner = self.around[inner.0 as usize];
        }
        inner == outer
    }
}

impl<'db> Builder<'db> {
    pub fn top_scope(&self) -> ScopeIndex {
        self.made.scopes.open.len() - 1
    }

    pub fn top_scope_id(&self) -> ScopeId {
        self.made.scopes.open.last().map_or(ScopeId(0), |scope| scope.id)
    }

    pub fn push_scope(&mut self) {
        let around: ScopeId = self.top_scope_id();
        let id = ScopeId(self.made.scopes.around.len() as u32);
        self.made.scopes.around.push(around);
        self.made.scopes.open.push(Scope { id, drops: SmallVec::new() });
    }

    /// Ends the innermost scope: drops what it has, the last one first.
    pub fn pop_scope(&mut self) {
        while !self.is_dead()
            && let Some(local) = self.made.scopes.open.last_mut().and_then(|scope| scope.drops.pop())
        {
            self.made.scopes.at_panic = None;
            self.drop_then_go_on(Place::of(local));
        }
        self.take_top_scope();
    }

    /// Closes the innermost scope without its drops, to be put back later.
    pub fn take_top_scope(&mut self) -> Scope {
        self.made.scopes.at_panic = None;
        self.made.scopes.open.pop().expect("a scope is open")
    }

    pub fn put_back_scope(&mut self, scope: Scope) {
        self.made.scopes.at_panic = None;
        self.made.scopes.open.push(scope);
    }

    pub fn drop_then_go_on(&mut self, place: Place<'db>) {
        let then: BlockId = self.new_block();
        self.end(End::Drop { place, what: DropWhat::All, flag: None, then });
        self.start(then);
    }

    /// Runs `make` in a scope of its own.
    pub fn in_scope<T>(&mut self, make: impl FnOnce(&mut Self) -> Done<T>) -> Done<T> {
        self.push_scope();
        let made: T = make(self)?;
        self.pop_scope();
        Ok(made)
    }

    /// Runs `make` in a scope whose end drops its temporaries: a statement, a
    /// condition, an arm.
    pub fn in_temporary_scope<T>(&mut self, make: impl FnOnce(&mut Self) -> Done<T>) -> Done<T> {
        self.in_scope(|builder| {
            let top: ScopeIndex = builder.top_scope();
            let outer: Option<ScopeIndex> = builder.made.scopes.temporaries.replace(top);
            let made: T = make(builder)?;
            builder.made.scopes.temporaries = outer;
            Ok(made)
        })
    }

    /// Runs `make` with its variables living until the end of `scope`.
    pub fn with_variables_in<T>(&mut self, scope: Option<ScopeIndex>, make: impl FnOnce(&mut Self) -> Done<T>) -> Done<T> {
        let outer: Option<ScopeIndex> = std::mem::replace(&mut self.made.scopes.variables, scope);
        let made: T = make(self)?;
        self.made.scopes.variables = outer;
        Ok(made)
    }

    /// Has `local` dropped when `scope` ends, however it does. Nothing happens
    /// for a type without anything to drop.
    pub fn drop_at_end_of(&mut self, scope: Option<ScopeIndex>, local: LocalId) {
        let Some(scope) = scope else { return };
        self.made.homes[local.0 as usize] = self.made.scopes.open[scope].id;
        if self.types.needs_drop(self.made.locals[local.0 as usize].ty) {
            self.made.scopes.open[scope].drops.push(local);
            self.made.scopes.at_panic = None;
        }
    }

    /// What a panic here drops: all that any scope has, the last one first,
    /// moved or not.
    pub fn at_panic(&mut self) -> Option<CleanupId> {
        if let Some(known) = self.made.scopes.at_panic {
            return known;
        }
        let mut first: Option<CleanupId> = None;
        for scope in 0..self.made.scopes.open.len() {
            for index in 0..self.made.scopes.open[scope].drops.len() {
                let local: LocalId = self.made.scopes.open[scope].drops[index];
                first = self.cleanup(local, first);
            }
        }
        self.made.scopes.at_panic = Some(first);
        first
    }

    /// `then` with `local` before it, where its drop does more than to free
    /// memory.
    fn cleanup(&mut self, local: LocalId, then: Option<CleanupId>) -> Option<CleanupId> {
        if !self.types.has_effect_when_dropped(self.made.locals[local.0 as usize].ty) {
            return then;
        }
        let all: &mut Vec<Cleanup<'db>> = &mut self.made.cleanups;
        let id: &mut CleanupId = self.made.scopes.cleanups.entry((local, then)).or_insert_with(|| {
            all.push(Cleanup::new(Place::of(local), None, then));
            CleanupId(all.len() as u32 - 1)
        });
        Some(*id)
    }

    /// Takes back `drop_at_end_of` in the innermost scope: a temporary was
    /// moved into the call or the value it was made for.
    pub fn forget_moved(&mut self, operands: &[Operand<'db>]) {
        self.made.scopes.at_panic = None;
        let Some(scope) = self.made.scopes.open.last_mut() else { return };
        for operand in operands {
            if let Operand::Move(place) = operand
                && place.path.is_empty()
                && let Some(index) = scope.drops.iter().rposition(|&local| local == place.local)
                && self.made.locals[place.local.0 as usize].name.is_none()
            {
                scope.drops.remove(index);
            }
        }
    }

    /// Forgets what the arm's and the guard's scopes would drop: the next
    /// alternative of the arm's pattern declares it again.
    pub fn forget_arm_drops(&mut self) {
        self.made.scopes.at_panic = None;
        for scope in self.made.scopes.open.iter_mut().rev().take(2) {
            scope.drops.clear();
        }
    }

    /// Runs `make`, which can be left by `break`, `continue` or `return`, and
    /// goes on where both ways out of it meet. With `is_loop` it starts again
    /// at its end.
    pub fn in_breakable(
        &mut self,
        label: Option<LabelId>,
        is_loop: bool,
        to: Place<'db>,
        make: impl FnOnce(&mut Self) -> Done<()>,
    ) -> Done<()> {
        let keeps: ScopeIndex = self.top_scope();
        self.made.scopes.breakable.push(Breakable {
            label,
            is_loop,
            keeps,
            to,
            breaks: Exits::default(),
            continues: Exits::default(),
        });
        let again: Option<BlockId> = is_loop.then(|| {
            let block: BlockId = self.new_block();
            self.made.blocks[block.0 as usize].start_at_panic = self.at_panic();
            self.goto(block);
            self.start(block);
            block
        });
        make(self)?;
        let left: Breakable<'db> = self.made.scopes.breakable.pop().expect("pushed above");
        if let Some(again) = again {
            self.goto(again);
            self.stop();
            self.build_exits(left.continues, Some(again));
        }
        if let Some(outside) = self.build_exits(left.breaks, None) {
            if !self.is_dead() {
                self.goto(outside);
            }
            self.start(outside);
        }
        Ok(())
    }

    /// `break`, `continue` or `return`, with the value it takes along.
    pub fn leave(&mut self, how: Leave, value: Option<Adjusted>) -> Done<()> {
        let breakable = &self.made.scopes.breakable;
        let found: Option<usize> = match how {
            Leave::Return => Some(0),
            Leave::Break(Some(label)) | Leave::Continue(Some(label)) => {
                breakable.iter().rposition(|it| it.label == Some(label))
            }
            Leave::Break(None) | Leave::Continue(None) => breakable.iter().rposition(|it| it.is_loop),
        };
        let Some(index) = found.filter(|&index| index < breakable.len()) else {
            return Err(self.mistake("`break`, `continue` or `return` with nothing to leave"));
        };
        if let Some(value) = value {
            let to: Place<'db> = breakable[index].to.clone();
            self.write(&to, value)?;
        }
        if self.is_dead() {
            return Ok(());
        }
        let current: BlockId = self.made.current;
        let Scopes { open, breakable, .. } = &mut self.made.scopes;
        let target = &mut breakable[index];
        let exits: &mut Exits = match how {
            Leave::Continue(_) => &mut target.continues,
            Leave::Break(_) | Leave::Return => &mut target.breaks,
        };
        leave_scopes(&open[target.keeps + 1..], exits, current);
        self.stop();
        Ok(())
    }

    /// The way that is in `current` now is one of a future that is dropped:
    /// drops everything that any scope has.
    pub fn leave_dropped(&mut self) {
        let current: BlockId = self.made.current;
        let Scopes { open, dropped, .. } = &mut self.made.scopes;
        leave_scopes(open, dropped, current);
        self.stop();
    }

    /// The block where all the ways of `leave_dropped` end.
    pub fn build_dropped_exits(&mut self) -> Option<BlockId> {
        let dropped: Exits = std::mem::take(&mut self.made.scopes.dropped);
        self.build_exits(dropped, None)
    }

    /// Runs `make`, which goes on where a condition is met. Gives the block
    /// that every `fail_condition` in it goes to.
    ///
    /// `keeps`: on that way everything in scopes inside this one is dropped.
    pub fn in_condition(&mut self, keeps: ScopeIndex, make: impl FnOnce(&mut Self) -> Done<()>) -> Done<BlockId> {
        let outer = self.made.scopes.condition.replace(Condition { keeps, exits: Exits::default() });
        make(self)?;
        let condition = std::mem::replace(&mut self.made.scopes.condition, outer).expect("set above");
        // Without a way out the condition is always met. The caller still
        // writes what comes after one that is not.
        Ok(self.build_exits(condition.exits, None).unwrap_or_else(|| self.new_dead_block()))
    }

    /// The condition is not met on the way that is in `current` now.
    pub fn fail_condition(&mut self) {
        if self.is_dead() {
            return;
        }
        let current: BlockId = self.made.current;
        let Scopes { open, condition, .. } = &mut self.made.scopes;
        let condition: &mut Condition = condition.as_mut().expect("inside a condition");
        leave_scopes(&open[condition.keeps + 1..], &mut condition.exits, current);
        self.stop();
    }

    /// Writes the drops of all ways out. Gives the block they end at: `end`,
    /// or a new one. `None`: there is no way out and no `end`.
    fn build_exits(&mut self, exits: Exits, end: Option<BlockId>) -> Option<BlockId> {
        if exits.entries.is_empty() {
            return end;
        }
        let end: BlockId = end.unwrap_or_else(|| self.new_block());
        let mut blocks: Vec<Option<BlockId>> = vec![None; exits.nodes.len() + 1];
        blocks[0] = Some(end);
        for &(_, first) in &exits.entries {
            let mut node: u32 = first;
            while blocks[node as usize].is_none() {
                blocks[node as usize] = Some(self.new_block());
                node = exits.nodes[node as usize - 1].1;
            }
        }
        let span: Span = self.span();
        // By node, what a panic still has to drop there.
        let mut at_panic: Vec<Option<CleanupId>> = vec![self.at_panic()];
        for (index, &(local, next)) in exits.nodes.iter().enumerate() {
            let rest: Option<CleanupId> = at_panic[next as usize];
            let here: Option<CleanupId> = self.cleanup(local, rest);
            at_panic.push(here);
            let (Some(block), Some(then)) = (blocks[index + 1], blocks[next as usize]) else { continue };
            let place: Place<'db> = Place::of(local);
            self.end_at(block, End::Drop { place, what: DropWhat::All, flag: None, then }, span);
            self.made.blocks[block.0 as usize].end_at_panic = rest;
        }
        for &(from, first) in &exits.entries {
            let to: BlockId = blocks[first as usize].expect("made above");
            self.end_at(from, End::Goto(to), span);
        }
        Some(end)
    }
}

/// Notes the way from `from` out of all of `scopes`.
fn leave_scopes(scopes: &[Scope], exits: &mut Exits, from: BlockId) {
    // Built from the end: the outermost scope's first drop comes last.
    let mut node: u32 = 0;
    for scope in scopes {
        for &local in &scope.drops {
            node = exits.node(local, node);
        }
    }
    exits.entries.push((from, node));
}
