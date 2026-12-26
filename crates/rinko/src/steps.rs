//! A function as plain steps: what Rinko makes of Rust source before it makes
//! machine code.
//!
//! Close to rustc's MIR, and named after it where the two agree: locals,
//! places, operands, blocks. `build` writes steps from rust-analyzer's types,
//! `code` turns them into machine code. Neither knows the other.
//!
//! Steps are written once for each function, not once for each type it is used
//! with: a type in them can still name the function's own parameters (`T`).
//! `World::fill` puts the real types in.

pub mod jumps;
mod path;
pub mod visit;

use std::path::PathBuf;

use hir_def::{AdtId, EnumVariantId, FunctionId, StaticId, VariantId};
use hir_ty::next_solver::{Const, GenericArgs, StoredTy, Ty};
use intern::Symbol;

use crate::refusal::Refusal;
use crate::world::{BodyKey, Instance, Resolved};

pub use path::Path;

/// A function, a closure, or what gives a constant or a static its value.
#[derive(Clone, Debug)]
pub struct Steps<'db> {
    /// First what the function returns (`RETURNED`), then its parameters, then
    /// everything else.
    pub locals: Vec<Local<'db>>,
    /// How many parameters there are: locals 1 to `param_count`.
    pub param_count: usize,
    /// First where the function starts (`START`).
    pub blocks: Vec<Block<'db>>,
    /// How many drop flags the steps use (`FlagId`). All start false.
    pub flag_count: usize,
    /// The closures and `async` blocks written inside this function.
    pub closures: Vec<BodyKey<'db>>,
    /// What steps and calls name as `at_panic`.
    pub cleanups: Vec<Cleanup<'db>>,
    /// The functions whose steps `shorten` copied in (`CopiedId`).
    pub copied: Vec<Copied<'db>>,
}

/// Which function a step was written in: 0 for the one that has it, `n` for
/// the one that `Steps::copied` has at `n - 1`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CopiedId(pub u32);

/// A function whose steps are a part of another one's.
///
/// Needed so that a panic still says where it is, and a `#[track_caller]`
/// function who called it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Copied<'db> {
    pub instance: Instance<'db>,
    pub called_at: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LocalId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockId(pub u32);

/// A yes or no the function keeps while it runs: whether a value that was
/// moved on only some of the ways here still has to be dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FlagId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CleanupId(pub u32);

pub const RETURNED: LocalId = LocalId(0);
pub const START: BlockId = BlockId(0);

#[derive(Clone, Debug)]
pub struct Local<'db> {
    pub ty: Ty<'db>,
    /// The variable's name in the source. `None`: a value in between.
    pub name: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Block<'db> {
    pub steps: Vec<Step<'db>>,
    pub end: End<'db>,
    pub end_span: Span,
    /// As `Step::at_panic`, for a call or a drop at the end, and for a way back
    /// to a loop's start, where the program can be told to stop. Leaves out
    /// what the call takes, and what is dropped.
    pub end_at_panic: Option<CleanupId>,
}

/// A value to drop when a panic leaves the function, and the one after it.
///
/// Only for what other code can notice: a `RefMut`, a `MutexGuard`, a file. A
/// value that only holds memory is left behind.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Cleanup<'db> {
    /// A local or a field of one. Or the same behind a local that is a
    /// reference or a raw pointer.
    pub place: Place<'db>,
    pub what: CleanupWhat,
    /// Drops it only when this says that it still holds a value.
    pub flag: Option<FlagId>,
    /// The place is in a variant, or in several, one inside the other. Drops it
    /// only when each enum holds that one.
    pub asks_variant: bool,
    /// The value's parts, when each has a local of its own (`shorten`): `place`
    /// is a local that nothing else names, and they are written into it right
    /// before the panic.
    pub parts: Vec<CleanupPart<'db>>,
    pub then: Option<CleanupId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CleanupWhat {
    Drop,
    /// Its own `Drop` has run: only the fields are left.
    DropParts,
    /// Drops nothing. The place is a pair, a `*mut T` and a `T` that goes where
    /// it points.
    ///
    /// For `*to = new` when the drop of the old value panics: whoever has `*to`
    /// drops what is in it once more.
    PutInPlace,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CleanupPart<'db> {
    /// From `Cleanup::place` on.
    pub path: Path<'db>,
    /// Copied: more than one list of drops can name it.
    pub value: Operand<'db>,
}

impl<'db> Cleanup<'db> {
    pub fn new(place: Place<'db>, flag: Option<FlagId>, then: Option<CleanupId>) -> Cleanup<'db> {
        Cleanup { place, what: CleanupWhat::Drop, flag, asks_variant: false, parts: Vec::new(), then }
    }
}

/// Where in the source something comes from, for a panic's message.
///
/// In bytes from the start of the function, or of the other item it is in: so
/// it stays right when the text above that changes (`World::location`). For
/// what a macro wrote: where the macro was called.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    pub start: u32,
    pub within: CopiedId,
}

impl Span {
    /// In the function itself.
    pub fn at(start: u32) -> Span {
        Span { start, within: CopiedId::default() }
    }
}

#[derive(Clone, Debug)]
pub struct Step<'db> {
    pub kind: StepKind<'db>,
    pub span: Span,
    /// What to drop first when the step panics: an index out of bounds, a
    /// number that grows too large. `None`: nothing.
    pub at_panic: Option<CleanupId>,
}

impl<'db> Step<'db> {
    /// A step that can't panic, or with nothing to drop then.
    pub fn new(kind: StepKind<'db>, span: Span) -> Step<'db> {
        Step { kind, span, at_panic: None }
    }
}

#[derive(Clone, Debug)]
pub enum StepKind<'db> {
    /// Works `value` out and writes it over the bytes of `to`. Drops nothing:
    /// what was there before was dropped by an `End::Drop`, or was never set.
    Set { to: Place<'db>, value: Value<'db> },
    SetFlag { flag: FlagId, to: bool },
    /// A call of an intrinsic that machine code does on the spot and that goes
    /// on after it. Only `shorten` writes it: it need not end a block.
    Intrinsic(Call<'db>),
}

/// A place in memory: a local, or a part of what it holds or points at.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Place<'db> {
    pub local: LocalId,
    pub path: Path<'db>,
}

/// One step from a place into a smaller one, or to what it points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part<'db> {
    /// What a reference, a raw pointer or a `Box` points at.
    Deref,
    /// A field of a struct, a union, a tuple or a closure (what it captured),
    /// or of the variant `Variant` chose. By its place in the source.
    Field(u32),
    /// Takes an enum as one of its variants. A `Field` follows. No check.
    Variant(EnumVariantId),
    /// An item of an array or a slice. Machine code checks the bounds.
    Index(LocalId),
    /// The item that is `plus` after `index`. A question before it has shown
    /// that there is one. Only in steps for machine code (`shorten::loops`).
    IndexInside { index: LocalId, plus: i32 },
    /// An item by a fixed place, in a pattern that has checked the length.
    /// `from_end`: 1 is the last item.
    ConstantIndex { offset: u64, from_end: bool },
    /// Part of an array or a slice, in a pattern that has checked the length:
    /// from item `from` up to `to`, or with `from_end` up to `to` items before
    /// the end.
    ///
    /// Of an array it is an array, of a slice it is a slice.
    Subslice { from: u32, to: u32, from_end: bool },
    /// The same bytes as another type.
    ///
    /// Needed where Rust sees two types as one and rust-analyzer does not
    /// say so: a `Box<T>` as the pointer in it.
    As(Ty<'db>),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Operand<'db> {
    /// Reads the place, which stays as it is.
    Copy(Place<'db>),
    /// Reads the place, which no longer holds a value: nothing drops it.
    Move(Place<'db>),
    Constant(Constant<'db>),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Constant<'db> {
    /// A number, `bool` or `char` as its bits, in the low bytes. A float: the
    /// bits of the float.
    Bits { bits: u128, ty: Ty<'db> },
    /// `"text"`.
    Str(Box<str>),
    /// `b"bytes"`: a `&'static [u8; N]`.
    Bytes(Box<[u8]>),
    /// `c"text"`, with its last 0: a `&'static CStr`.
    CStr(Box<[u8]>),
    /// A value with no bytes: a unit struct, `()`, a function's own type.
    NoBytes(Ty<'db>),
    /// A constant or an associated constant by name, or a `const { … }` block.
    Named(Box<NamedConst<'db>>),
    /// A `const N: usize` parameter, and any other constant the type system
    /// works out.
    Param { value: Const<'db>, ty: Ty<'db> },
    /// The address of a static: a `&'static T`, or a `*mut T` for a
    /// `static mut`.
    Static { id: StaticId, ty: Ty<'db> },
    /// A borrowed constant expression, such as `&[1, 2, 3]` or `&None`. It
    /// lives as long as the program. The number is its place in
    /// `Built::promoted`.
    Promoted { index: u32, ty: Ty<'db> },
    /// The same of any function, for one whose steps were copied into another
    /// (`shorten`).
    PromotedOf { instance: Box<Instance<'db>>, ty: Ty<'db> },
}

/// A constant that has steps of its own to work out its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NamedConst<'db> {
    /// The constant, or a trait's: `World::resolve_const` finds the impl's.
    pub id: ConstBody<'db>,
    pub args: GenericArgs<'db>,
    pub ty: Ty<'db>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConstBody<'db> {
    Const(hir_def::ConstId),
    /// `const { … }`, an array's length, a parameter's default.
    Anon(hir_ty::db::AnonConstId<'db>),
}

#[derive(Clone, Debug)]
pub enum Value<'db> {
    Use(Operand<'db>),
    /// An array of `count` copies. An item with a value that is not `Copy` is
    /// a constant, or there is one of it.
    Repeat { item: Operand<'db>, count: Const<'db> },
    /// The address of a place, as a reference or a raw pointer: both are the
    /// same bytes. Of a slice, `str` or `dyn` place it has the length or the
    /// table too.
    Address(Place<'db>),
    /// How many items an array or a slice has.
    Len(Place<'db>),
    Cast { how: Cast, from: Operand<'db>, to: Ty<'db> },
    /// Both sides are numbers, `bool`, `char` or raw pointers of one type, but
    /// for a shift, whose sides may differ. Also `==` and `<` of raw
    /// pointers and function pointers.
    ///
    /// `+`, `-`, `*`, a shift, `/` and `%` panic as they do in a debug build
    /// where the function's crate asks for it (`World::checks_overflow`);
    /// `/` and `%` by 0 always do. Machine code adds the check.
    Binary { op: BinaryOp, left: Operand<'db>, right: Operand<'db> },
    Not(Operand<'db>),
    /// Panics at the smallest number where overflow is checked.
    Negate(Operand<'db>),
    /// Which variant an enum holds: the number `as` gives, as the enum's
    /// `repr` type (`isize` when it has none).
    Discriminant(Place<'db>),
    /// A struct, a tuple, an array, a closure or an enum's variant from all of
    /// its fields, in the order of the source.
    Aggregate { of: Aggregate<'db>, fields: Vec<Operand<'db>> },
}

#[derive(Clone, Debug)]
pub enum Aggregate<'db> {
    /// The array's own type.
    Array(Ty<'db>),
    Tuple(Ty<'db>),
    /// A struct or an enum's variant, with the type of the whole.
    Adt { variant: VariantId, ty: Ty<'db> },
    /// One field of a union: `fields` has that one.
    Union { field: u32, ty: Ty<'db> },
    Closure(Ty<'db>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cast {
    /// Between numbers, `char`, `bool` and floats, as `as` does it.
    Number,
    /// Between pointers of any kind, and between a pointer and an integer. A
    /// pointer with a length or a table loses it when the target has none.
    Pointer,
    /// A function's own type, or a closure that captures nothing, into a
    /// function pointer.
    FunctionPointer,
    /// `&[T; N]` into `&[T]`, `Box<T>` into `Box<dyn Trait>` and all others of
    /// that kind: `CoerceUnsized`.
    Unsize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    /// `wrapping_add`: without a check, in every crate. Also a sum that is
    /// known to fit. Only `shorten` writes these three.
    AddWraps,
    SubWraps,
    MulWraps,
    Div,
    Rem,
    BitXor,
    BitAnd,
    BitOr,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl BinaryOp {
    /// Whether it gives a `bool`, whatever it is about.
    pub fn is_comparison(self) -> bool {
        matches!(self, BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge)
    }
}

/// How a block ends.
#[derive(Clone, Debug)]
pub enum End<'db> {
    Goto(BlockId),
    /// Goes on where `value`'s bits are listed, else at `otherwise`. `value`:
    /// an integer, `bool` or `char`. A negative number is listed as the bits
    /// of its own type.
    Switch { value: Operand<'db>, targets: Vec<(u128, BlockId)>, otherwise: BlockId },
    Return,
    /// No way leads here. Machine code stops the program if one does, and
    /// says what the source lacks: `why`, as in `Gap::text`.
    Unreachable { why: Option<Box<str>> },
    /// What comes here can't be made into code. The whole function is refused
    /// for it when a way still leads here at the end.
    Refused(Box<Refusal>),
    /// Drops what `place` holds, when `flag` says that it still holds it.
    Drop { place: Place<'db>, what: DropWhat, flag: Option<FlagId>, then: BlockId },
    Call(Call<'db>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DropWhat {
    /// Everything, with its own `Drop`.
    All,
    /// A `Box` whose value was moved out: only its memory is freed.
    BoxMemory,
}

#[derive(Clone, Debug)]
pub struct Call<'db> {
    pub what: Callee<'db>,
    /// Not the call's own location: a `#[track_caller]` function gets that
    /// from machine code.
    pub args: Vec<Operand<'db>>,
    pub to: Place<'db>,
    /// `None`: the function never returns.
    pub then: Option<BlockId>,
}

#[derive(Clone, Debug)]
pub enum Callee<'db> {
    /// A function by name. Of a trait's function `World::resolve` finds the
    /// impl's, once the types are known.
    Function { id: FunctionId, args: GenericArgs<'db> },
    /// The same with the types known: where `World::resolve` sends it.
    Known(Box<Resolved<'db>>),
    /// A function pointer.
    Pointer(Operand<'db>),
}

/// A function's steps, with the constants it borrows.
/// The names in a body, with all that macros put there: of everything the source
/// uses, and of its variables.
#[derive(Clone, Debug, Default)]
pub struct Names {
    pub all: Box<[Symbol]>,
    /// Those whose value or size makes a type what it is: `[0; COUNT]`,
    /// `[0; size_of::<Head>()]`.
    pub in_lengths: Box<[Symbol]>,
    /// The functions that it calls or has the address of, but for those of
    /// traits.
    pub functions: Box<[FunctionId]>,
    /// The project's types that its expressions, patterns and variables have,
    /// however deep.
    pub types: Box<[AdtId]>,
    /// The files that it takes in: `include_str!`, `include_bytes!`.
    pub files: Box<[PathBuf]>,
}

#[derive(Clone, Debug)]
pub struct Built<'db> {
    pub steps: Steps<'db>,
    /// `&[1, 2, 3]` and the like: each as the steps that make the value,
    /// with no parameter. `Constant::Promoted` is its address.
    pub promoted: Vec<Steps<'db>>,
    /// Only for the body of an `async` block: `steps` is its `Future::poll`.
    pub coroutine: Option<Coroutine<'db>>,
    /// Empty in a crate that nobody edits.
    pub names: Names,
    /// What the source lacks here, in all closures too. Empty in a crate that
    /// nobody edits.
    pub gaps: Box<[Gap]>,
}

/// A `match` or a `let` that has no code for some values. It runs until one of
/// them comes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gap {
    pub span: Span,
    /// "no code for `Handler::Saved` yet".
    pub text: Box<str>,
}

/// What an `async` block needs beside its `poll`.
///
/// Its fields: what it captured, then its state, a `u32`, then `Kept::types`.
#[derive(Clone, Debug)]
pub struct Coroutine<'db> {
    /// Drops the future behind its one parameter, a `*mut`.
    pub at_drop: Steps<'db>,
    pub kept: Kept,
}

/// The variables of an `async` block that a future keeps while it waits.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Kept {
    /// As the function around it has them, with its own parameters.
    pub types: Vec<StoredTy>,
    /// For each place where it waits, those it needs later: indexes into
    /// `types`.
    pub at_waits: Vec<Vec<u32>>,
    /// Pairs that can hold a value at the same time. All others may share
    /// their memory.
    pub together: Vec<(u32, u32)>,
}

impl<'db> Part<'db> {
    /// `Subslice`. `None`: the list is longer than 4 billion items.
    pub fn subslice(from: u64, to: u64, from_end: bool) -> Option<Part<'db>> {
        Some(Part::Subslice { from: u32::try_from(from).ok()?, to: u32::try_from(to).ok()?, from_end })
    }
}

impl<'db> Place<'db> {
    pub fn of(local: LocalId) -> Place<'db> {
        Place { local, path: Path::new() }
    }

    pub fn then(&self, part: Part<'db>) -> Place<'db> {
        let mut place: Place<'db> = self.clone();
        place.path.push(part);
        place
    }
}

impl<'db> Steps<'db> {
    pub fn local(&self, id: LocalId) -> &Local<'db> {
        &self.locals[id.0 as usize]
    }

    pub fn block(&self, id: BlockId) -> &Block<'db> {
        &self.blocks[id.0 as usize]
    }

    /// The function that came with the step at `span`. `None`: the step is this
    /// function's own.
    pub fn copied_at(&self, span: Span) -> Option<&Copied<'db>> {
        Some(&self.copied[span.within.0.checked_sub(1)? as usize])
    }
}

// A round keeps millions of steps: a step that grows takes memory by the
// gigabyte.
const _: () = assert!(size_of::<Step<'_>>() <= 128 && size_of::<Place<'_>>() <= 24);
