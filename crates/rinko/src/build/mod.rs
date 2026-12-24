//! From Rust as rust-analyzer reads it to `Steps`.
//!
//! Does what `rustc_mir_build` does, and its next passes where they change
//! what a program does: each value is moved, copied and dropped when rustc
//! would, temporaries live as long, and the order of evaluation is the same.
//! `tidy` and the choice of what gets a temporary of its own only make the
//! result shorter.
//!
//! How to read it: `Builder::write` puts an expression's value into a place,
//! `operand` makes something an operator or a call takes, `place` finds the
//! place an expression names. Each calls the others for the parts.

mod assign;
mod bits;
mod built_in;
mod calls;
pub mod check;
mod cleanups;
mod closures;
mod constants;
mod coroutines;
mod decide;
mod drops;
mod gaps;
mod include;
mod kept;
pub mod library;
mod lifetimes;
mod literals;
mod matches;
mod moves;
mod named;
mod names;
mod offset;
mod operators;
mod patterns;
mod places;
mod print_tokens;
mod promote;
mod scopes;
pub mod show;
mod spans;
mod statements;
mod states;
mod tidy;
mod types;
mod uses;
mod values;
mod visit;
mod write;

use std::mem;

use hir_def::expr_store::{Body, ExpressionStore};
use hir_def::hir::{BindingId, Expr, ExprId, Pat, PatId};
use hir_def::resolver::HasResolver;
use hir_def::signatures::FunctionSignature;
use hir_def::{ExpressionStoreOwnerId, FunctionId};
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::infer::DbInternerInferExt;
use hir_ty::next_solver::{DbInterner, Ty, TypingMode};
use hir_ty::{Adjustment, InferBodyId, InferenceResult};
use rustc_hash::FxHashMap;

use crate::refusal::Refusal;
use crate::steps::*;
use crate::world::BodyKey;
use gaps::Taker;
use scopes::Scopes;
use spans::Spans;
use types::Types;

pub use show::{show, show_steps};
pub use states::{FIRST_WAIT, state_type};

pub(crate) type Done<T> = Result<T, Refusal>;

/// The steps of a body: a function's, a closure's, or what works a constant or
/// a static out.
///
/// Types in them stay as the function has them, with its own parameters.
pub fn build<'db>(db: &'db dyn HirDatabase, of: BodyKey<'db>) -> Done<Built<'db>> {
    build_with(db, of, false)
}

/// `checks_all`: looks for values that are used after they moved in someone
/// else's crate too, though rustc has compiled that one. Only a test wants it.
pub fn build_with<'db>(db: &'db dyn HirDatabase, of: BodyKey<'db>, checks_all: bool) -> Done<Built<'db>> {
    let owner: InferBodyId<'db> = of.owner(db);
    let mut builder: Builder<'db> = Builder::new(db, owner);
    builder.checks_uses = builder.is_local_crate || checks_all;
    builder.refuse_errors()?;
    let names: Names = if builder.is_local_crate { named::names_in(builder.store, builder.infer, db) } else { Names::default() };
    let gaps: Box<[Gap]> = builder.find_gaps();
    match of {
        BodyKey::Coroutine(id) => {
            let (steps, coroutine) = builder.coroutine(id)?;
            return Ok(Built { steps, promoted: builder.promoted, coroutine: Some(coroutine), names, gaps });
        }
        BodyKey::Function(id) => builder.function(id)?,
        BodyKey::Closure(id) => builder.closure(id)?,
        BodyKey::Const(_) | BodyKey::Static(_) => {
            let (_, root) = owner.store_and_root_expr(db);
            builder.constant(Adjusted::fully(&builder, root))?;
        }
    }
    let steps: Steps<'db> = builder.finish()?;
    Ok(Built { steps, promoted: builder.promoted, coroutine: None, names, gaps })
}

/// An expression with the first `count` of its adjustments: the `&`, `*` and
/// conversions Rust adds by itself, such as the `&mut` in `list.push(1)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Adjusted {
    pub id: ExprId,
    pub count: usize,
}

impl Adjusted {
    pub fn fully(builder: &Builder<'_>, id: ExprId) -> Adjusted {
        Adjusted { id, count: builder.adjustments(id).len() }
    }

    /// As it stands in the source.
    pub fn plain(id: ExprId) -> Adjusted {
        Adjusted { id, count: 0 }
    }

    pub fn without_last(self) -> Adjusted {
        Adjusted { id: self.id, count: self.count - 1 }
    }
}

/// Turns one body into steps.
pub(crate) struct Builder<'db> {
    pub db: &'db dyn HirDatabase,
    pub owner: InferBodyId<'db>,
    pub store_owner: ExpressionStoreOwnerId,
    pub store: &'db ExpressionStore,
    pub infer: &'db InferenceResult<'db>,
    pub types: Types<'db>,
    pub names: names::Names<'db>,
    pub spans: Spans<'db>,
    /// The expression the next steps come from.
    pub here: ExprId,
    pub made: Made<'db>,
    pub promoted: Vec<Steps<'db>>,
    promoted_exprs: FxHashMap<Adjusted, u32>,
    /// Of the files that `include_bytes!` has put in so far.
    included_lengths: Vec<u64>,
    /// As `Built::gaps`, with their texts.
    gaps: Vec<(Taker, Box<str>)>,
    /// Whether the person can change this source: a crate of the project.
    is_local_crate: bool,
    /// Whether to look for values that are used after they moved. rustc has
    /// done that for everyone else's crates.
    checks_uses: bool,
}

/// The steps made so far, and what is known at this point of them.
///
/// Apart from `Builder` so that a borrowed constant expression gets its own.
pub(crate) struct Made<'db> {
    pub locals: Vec<Local<'db>>,
    /// By local, the scope it belongs to: nobody needs it after that ends.
    pub homes: Vec<scopes::ScopeId>,
    pub param_count: usize,
    pub blocks: Vec<OpenBlock<'db>>,
    /// Where the next step goes.
    pub current: BlockId,
    pub scopes: Scopes<'db>,
    pub extended: lifetimes::Extended,
    /// The local of each variable declared so far.
    pub variables: FxHashMap<BindingId, LocalId>,
    /// Variables that are reached through a reference, and the local that has
    /// it. In a `match` guard every one of the arm is: its value moves only
    /// after the guard says yes.
    pub by_reference: Vec<(BindingId, LocalId)>,
    /// What a closure's body reads of the function around it.
    pub captures: Option<closures::Captures<'db>>,
    pub closures: Vec<BodyKey<'db>>,
    /// Up to `drops::settle` every list has all that its scopes have, moved or
    /// not.
    pub cleanups: Vec<Cleanup<'db>>,
    /// Places that a value with something to drop was moved out of.
    pub moved: Vec<Place<'db>>,
    /// By the local that is an index: where the last `list[index]` with it is
    /// in the source. A panic names that place, and not the whole `match` that
    /// asks for the item.
    pub indexes: FxHashMap<LocalId, Span>,
    /// The variables of `let x;`.
    pub set_later: Vec<LocalId>,
    /// The targets of `(a, b.c) = …`, each with the place of its new value.
    /// `None`: outside of one.
    pub targets: Option<Vec<(ExprId, Place<'db>)>>,
    /// Whether this makes a constant or a static: what it borrows may be a
    /// part of its value, and then lives as long as the program.
    pub is_constant: bool,
    unit: Option<LocalId>,
    /// Whether this is the body of an `async` block.
    pub is_coroutine: bool,
    /// The places where it waits.
    pub waits: Vec<coroutines::Wait>,
    is_dropped_now: Option<LocalId>,
    /// While a guard is written: the scope its temporaries live in.
    pub guard_scope: Option<scopes::ScopeIndex>,
    /// The temporaries of guards. A guard is written once for each alternative
    /// of its pattern, and the arm drops them once: all share the same locals.
    pub guard_temporaries: FxHashMap<Adjusted, LocalId>,
}

/// A block whose end may still be missing.
#[derive(Clone)]
pub(crate) struct OpenBlock<'db> {
    pub steps: Vec<Step<'db>>,
    pub end: Option<End<'db>>,
    pub end_span: Span,
    pub end_at_panic: Option<CleanupId>,
    /// Of a drop that makes room for a new value: that value's local.
    pub replaced_by: Option<LocalId>,
    /// Only for a loop's start: `Block::end_at_panic` of the ways back to it.
    pub start_at_panic: Option<CleanupId>,
    /// No way leads here: it holds what follows a `return` or a `break`. Its
    /// steps are left out.
    is_dead: bool,
}

impl<'db> OpenBlock<'db> {
    fn new(is_dead: bool) -> OpenBlock<'db> {
        OpenBlock { steps: Vec::new(), end: None, end_span: Span::default(), end_at_panic: None, replaced_by: None, start_at_panic: None, is_dead }
    }

    fn ending(end: End<'db>) -> OpenBlock<'db> {
        OpenBlock { end: Some(end), ..OpenBlock::new(false) }
    }
}

impl<'db> Made<'db> {
    fn new() -> Made<'db> {
        Made {
            locals: Vec::new(),
            homes: Vec::new(),
            param_count: 0,
            blocks: vec![OpenBlock::new(false)],
            current: START,
            scopes: Scopes::new(),
            extended: lifetimes::Extended::default(),
            variables: FxHashMap::default(),
            by_reference: Vec::new(),
            captures: None,
            closures: Vec::new(),
            cleanups: Vec::new(),
            moved: Vec::new(),
            indexes: FxHashMap::default(),
            set_later: Vec::new(),
            targets: None,
            is_constant: false,
            unit: None,
            is_coroutine: false,
            waits: Vec::new(),
            is_dropped_now: None,
            guard_scope: None,
            guard_temporaries: FxHashMap::default(),
        }
    }

    fn span_of_index(&self, place: &Place<'db>) -> Option<Span> {
        place.path.iter().rev().find_map(|part| if let Part::Index(index) = part { self.indexes.get(index).copied() } else { None })
    }
}

impl<'db> Builder<'db> {
    fn new(db: &'db dyn HirDatabase, owner: InferBodyId<'db>) -> Builder<'db> {
        let store_owner: ExpressionStoreOwnerId = owner.expression_store_owner(db);
        let (store, source_map) = ExpressionStore::with_source_map(db, store_owner);
        let resolver = owner.resolver(db);
        let krate: base_db::Crate = resolver.krate();
        let interner: DbInterner<'db> = DbInterner::new_with(db, krate);
        let infcx = interner.infer_ctxt().build(TypingMode::non_body_analysis());
        let (_, root) = owner.store_and_root_expr(db);
        Builder {
            db,
            owner,
            store_owner,
            store,
            infer: InferenceResult::of(db, owner),
            types: Types::new(db, krate, infcx, db.trait_environment(owner.generic_def(db))),
            names: names::Names::new(resolver),
            spans: Spans::new(db, source_map, store_owner, krate.data(db).edition),
            here: root,
            made: Made::new(),
            promoted: Vec::new(),
            promoted_exprs: FxHashMap::default(),
            included_lengths: Vec::new(),
            gaps: Vec::new(),
            is_local_crate: krate.data(db).origin.is_local(),
            checks_uses: false,
        }
    }

    fn find_gaps(&mut self) -> Box<[Gap]> {
        if !self.is_local_crate {
            return Box::default();
        }
        self.gaps = gaps::gaps_in(self.db, self.owner, self.store);
        let with_place = |(taker, text): &(Taker, Box<str>)| {
            let span: Span = match *taker {
                Taker::Match(id) => self.spans.of_expr(id),
                Taker::Let(id) => self.spans.of_pat(id),
            };
            Gap { span, text: text.clone() }
        };
        self.gaps.iter().map(with_place).collect()
    }

    /// The end of a way that only a value with no code takes. `may_be_one`: when
    /// `gaps` has none there, one may come all the same.
    fn end_at_gap(&mut self, of: Taker, may_be_one: bool) {
        let known: Option<Box<str>> = self.gaps.iter().find(|(taker, _)| *taker == of).map(|(_, text)| text.clone());
        let why: Option<Box<str>> = known.or_else(|| (may_be_one && self.is_local_crate).then(|| "no code for this value yet".into()));
        self.end(End::Unreachable { why });
    }

    /// Steps of a body with a type error would do anything at all.
    ///
    /// A type error in someone else's crate is rust-analyzer's own: rustc has
    /// compiled that crate. The steps are right all the same where every type
    /// in them is known, and `finish` looks at that.
    fn refuse_errors(&mut self) -> Done<()> {
        if self.infer.is_erroneous() {
            return Err(self.mistake("no types can be worked out"));
        }
        if !self.infer.has_type_mismatches() || !self.is_local_crate {
            return Ok(());
        }
        let wrong = self.store.exprs().map(|(id, _)| id).filter(|&id| self.infer.expr_has_type_mismatch(id));
        let first: Option<Span> = wrong.map(|id| self.spans.of_expr(id)).min_by_key(|span| span.start);
        Err(Refusal::mistake("a type error", first.unwrap_or_default()))
    }

    /// Types that rust-analyzer could not work out have no size to make room
    /// for.
    fn refuse_unknown_types(&mut self, steps: &Steps<'db>) -> Done<()> {
        if !self.infer.has_errors {
            return Ok(());
        }
        let is_unknown = |ty: Ty<'db>| ty.references_non_lt_error();
        let mut has_unknown: bool = steps.locals.iter().any(|local| is_unknown(local.ty));
        for block in &steps.blocks {
            if let End::Call(Call { what: Callee::Function { args, .. }, .. }) = &block.end {
                has_unknown |= args.types().any(is_unknown);
            }
        }
        if has_unknown { Err(self.mistake("a type that can't be worked out")) } else { Ok(()) }
    }

    fn function(&mut self, id: FunctionId) -> Done<()> {
        let signature = FunctionSignature::of(self.db, id);
        if signature.is_gen() {
            return Err(self.refuse("gen functions"));
        }
        let interner: DbInterner<'db> = self.types.interner();
        let declared = self.db.callable_item_signature(id.into()).instantiate_identity().skip_norm_wip();
        let declared = interner.liberate_late_bound_regions(id.into(), declared);
        let mut param_types = declared.inputs().iter().copied();

        let body: &'db Body = Body::of(self.db, id.into());
        let root: ExprId = body.root_expr();
        if matches!(self.store[root], Expr::Missing) {
            return Err(self.refuse("a function without a body"));
        }
        let written: Ty<'db> = self.type_of(Adjusted::fully(self, root));
        // The body's own type says what an `impl Trait` is. One that never
        // ends says nothing.
        self.new_local(if written.is_never() { declared.output() } else { written }, None);
        let mut params: Vec<Param> = Vec::with_capacity(body.params.len() + 1);
        if let Some(this) = body.self_param {
            params.push(Param::Variable(this.formal));
        }
        params.extend(body.params.iter().map(|param| Param::Pattern(param.formal)));
        for &param in &params {
            let Some(ty) = param_types.next() else { return Err(self.mistake("a parameter without a type")) };
            self.add_param(param, ty);
        }
        self.body_with_params(&params, Adjusted::fully(self, root))
    }

    /// Adds a parameter's local, and its variable when it is only a name.
    pub(crate) fn add_param(&mut self, param: Param, ty: Ty<'db>) {
        let variable: Option<BindingId> = match param {
            Param::Variable(id) => Some(id),
            Param::Pattern(pat) => self.plain_variable(pat),
        };
        let name: Option<String> = variable.map(|id| self.store[id].name.as_str().to_owned());
        let local: LocalId = self.new_local(ty, name);
        self.made.param_count += 1;
        if let Some(id) = variable {
            self.made.variables.insert(id, local);
        }
    }

    /// Everything after the parameters' locals exist: takes them apart, runs
    /// the body, drops what is left of them, last one first.
    ///
    /// The parameters are the last `params.len()` locals: a closure has one
    /// more before them, itself.
    pub(crate) fn body_with_params(&mut self, params: &[Param], root: Adjusted) -> Done<()> {
        let first: usize = self.made.locals.len() - params.len();
        self.push_scope();
        self.in_breakable(None, false, Place::of(RETURNED), |builder| {
            builder.in_scope(|builder| {
                let scope: usize = builder.top_scope();
                builder.made.scopes.variables = Some(scope);
                builder.made.scopes.temporaries = Some(scope);
                for local in 1..first {
                    builder.drop_at_end_of(Some(scope), LocalId(local as u32));
                }
                for (index, &param) in params.iter().enumerate() {
                    let local = LocalId((first + index) as u32);
                    builder.drop_at_end_of(Some(scope), local);
                    if let Param::Pattern(pat) = param
                        && builder.plain_variable(pat).is_none()
                    {
                        builder.declare_variables(pat);
                        builder.take_apart(pat, places::OpenPlace::of(local))?;
                    }
                }
                builder.in_temporary_scope(|builder| builder.write(&Place::of(RETURNED), root))
            })
        })?;
        self.pop_scope();
        self.end(End::Return);
        Ok(())
    }

    /// Turns what is made so far into finished steps, with the drops that are
    /// really needed.
    pub(crate) fn finish(&mut self) -> Done<Steps<'db>> {
        let mut made: Made<'db> = self.take_made();
        if self.checks_uses {
            self.refuse_misuse(&made)?;
        }
        let flag_count: usize = drops::settle(&self.types, &mut made).map_err(|what| self.refuse(what))?;
        self.finished(made, flag_count)
    }

    fn take_made(&mut self) -> Made<'db> {
        mem::replace(&mut self.made, Made::new())
    }

    fn finished(&mut self, made: Made<'db>, flag_count: usize) -> Done<Steps<'db>> {
        let Made { locals, param_count, blocks, closures, cleanups, .. } = made;
        let blocks: Vec<Block<'db>> = tidy::tidy(blocks, !cleanups.is_empty()).map_err(|what| self.refuse(what))?;
        let mut steps = Steps { locals, param_count, blocks, flag_count, closures, cleanups, scopes: Vec::new() };
        steps.closures.dedup();
        include::fill_lengths(self.types.interner(), &mut steps, &self.included_lengths);
        self.refuse_unknown_types(&steps)?;
        Ok(steps)
    }

    pub fn refuse(&mut self, what: impl Into<String>) -> Refusal {
        let span: Span = self.span();
        Refusal::new(what, span)
    }

    /// For source that does not compile. In someone else's crate it does: there
    /// rust-analyzer is wrong.
    pub fn mistake(&mut self, what: impl Into<String>) -> Refusal {
        let span: Span = self.span();
        match self.is_local_crate {
            true => Refusal::mistake(what, span),
            false => Refusal::new(format!("code that rust-analyzer reads wrong: {}", what.into()), span),
        }
    }

    pub fn adjustments(&self, id: ExprId) -> &'db [Adjustment] {
        self.infer.expr_adjustments.get(&id).map_or(&[], |all| all)
    }

    pub fn type_of(&self, expr: Adjusted) -> Ty<'db> {
        match expr.count {
            0 => self.infer.expr_ty(expr.id),
            count => self.adjustments(expr.id)[count - 1].target.as_ref(),
        }
    }

    /// The variable of a pattern that is only a name.
    pub fn plain_variable(&self, pat: PatId) -> Option<BindingId> {
        use hir_ty::ByRef;
        match self.store[pat] {
            Pat::Bind { id, subpat: None } => match self.infer.binding_mode(pat) {
                Some(mode) if mode.0 != ByRef::No => None,
                _ => Some(id),
            },
            _ => None,
        }
    }

    /// Runs `make` with `here` at this expression, so that its steps say where
    /// they come from.
    pub fn at<T>(&mut self, id: ExprId, make: impl FnOnce(&mut Self) -> T) -> T {
        let before: ExprId = self.here;
        if self.spans.has_place(id) {
            self.here = id;
        }
        let made: T = make(self);
        self.here = before;
        made
    }

    pub fn span(&mut self) -> Span {
        self.spans.of_expr(self.here)
    }

    pub fn new_local(&mut self, ty: Ty<'db>, name: Option<String>) -> LocalId {
        self.made.locals.push(Local { ty, name });
        self.made.homes.push(self.top_scope_id());
        LocalId(self.made.locals.len() as u32 - 1)
    }

    /// A local for a value in between.
    pub fn new_temp(&mut self, ty: Ty<'db>) -> LocalId {
        self.new_local(ty, None)
    }

    /// Where a `()` goes. All of them share one local: it has no bytes.
    pub fn unit_place(&mut self) -> Place<'db> {
        let ty: Ty<'db> = self.types.unit();
        let local: LocalId = match self.made.unit {
            Some(local) => local,
            None => self.new_temp(ty),
        };
        self.made.unit = Some(local);
        Place::of(local)
    }

    pub fn new_block(&mut self) -> BlockId {
        self.add_block(false)
    }

    pub fn new_dead_block(&mut self) -> BlockId {
        self.add_block(true)
    }

    fn add_block(&mut self, is_dead: bool) -> BlockId {
        self.made.blocks.push(OpenBlock::new(is_dead));
        BlockId(self.made.blocks.len() as u32 - 1)
    }

    /// Goes on in `block`.
    pub fn start(&mut self, block: BlockId) {
        self.made.current = block;
    }

    /// Whether no way leads here: after a `return`, for one.
    pub fn is_dead(&self) -> bool {
        self.made.blocks[self.made.current.0 as usize].is_dead
    }

    pub fn push(&mut self, mut kind: StepKind<'db>) {
        if self.is_dead() {
            return;
        }
        let mut span: Span = self.span();
        visit::places_of_step(&mut kind, &mut |place, _| span = self.made.span_of_index(place).unwrap_or(span));
        let at_panic: Option<CleanupId> = if cleanups::can_step_panic(&mut kind) { self.at_panic() } else { None };
        self.made.blocks[self.made.current.0 as usize].steps.push(Step { kind, span, at_panic });
    }

    pub fn set(&mut self, to: Place<'db>, value: Value<'db>) {
        self.push(StepKind::Set { to, value });
    }

    pub fn set_temp(&mut self, ty: Ty<'db>, value: Value<'db>) -> LocalId {
        let temp: LocalId = self.new_temp(ty);
        self.set(Place::of(temp), value);
        temp
    }

    /// Ends the current block. The caller goes on with `start` or `stop`.
    pub fn end(&mut self, end: End<'db>) {
        let span: Span = self.span();
        self.end_from(span, end);
    }

    /// As `end`, for one that comes from another place than `here`.
    pub fn end_from(&mut self, mut span: Span, mut end: End<'db>) {
        if let End::Switch { value: Operand::Copy(place) | Operand::Move(place), .. } = &end {
            span = self.made.span_of_index(place).unwrap_or(span);
        }
        if cleanups::can_end_panic(&mut end) {
            self.made.blocks[self.made.current.0 as usize].end_at_panic = self.at_panic();
        }
        self.end_at(self.made.current, end, span);
    }

    pub fn end_at(&mut self, block: BlockId, end: End<'db>, span: Span) {
        let block: &mut OpenBlock<'db> = &mut self.made.blocks[block.0 as usize];
        debug_assert!(block.end.is_none(), "a block ends twice");
        block.end = Some(end);
        block.end_span = span;
    }

    pub fn goto(&mut self, to: BlockId) {
        self.end(End::Goto(to));
    }

    /// After an end from which nothing goes on here: what follows in the
    /// source is dead.
    pub fn stop(&mut self) {
        let dead: BlockId = self.new_dead_block();
        self.start(dead);
    }
}

/// A parameter: `self`, or a pattern.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Param {
    Variable(BindingId),
    Pattern(PatId),
}
