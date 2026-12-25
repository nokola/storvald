//! From `Steps` to machine code, with Cranelift.
//!
//! How to read it: `make` sets a `Maker` up. `body` walks through the steps
//! and asks the others for each: `spot` where something is kept, `held` for a
//! value in the middle of the work, `call`, `number`, `cast`, `variant` for
//! what is done with it. `written` has the functions no source has, such as
//! what drops a `Vec`, as steps too. `finish` turns the result into what the
//! player takes.

mod body;
mod c_rules;
mod call;
mod cast;
mod cleanup;
mod constant;
mod finish;
mod fold;
mod held;
mod intrinsics;
mod lines;
mod locals;
mod maker;
mod number;
mod panic;
mod pass;
mod plain;
mod pointer;
mod shape;
mod spot;
mod table;
mod target;
mod variant;
pub(crate) mod written;

use std::sync::Arc;

use base_db::Crate;
use cranelift_codegen::Context;
use cranelift_codegen::ir::{Function as IrFunction, UserFuncName};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use hir_def::ExternBlockId;
use hir_ty::next_solver::Ty;
use rinko_player::message::{Data, Function};
use rinko_player::name::Name;

use crate::refusal::Refusal;
use crate::shorten::{self, Checks, MadeShort, Short, Shortener, Unrolled};
use crate::steps::{Block, BlockId, Built, Call, Callee, End, Span, Steps};
use crate::world::{BodyKey, Convention, Instance, Reads, Resolved, Signature, StartLine, TypeLayout, World};
use body::is_in_loop;
use lines::Lines;
use maker::{Links, Maker};
use pass::Passing;
use shape::Shape;

pub(crate) use fold::{calculated, cast_number, low_bytes};
pub use panic::is_location;
pub use target::{Options, Target};

/// Finds the steps of another function.
///
/// Needed for constants, where a simple one is worked out where it is used,
/// and for small functions, which are copied into those that call them.
pub trait Bodies<'db> {
    fn built(&self, of: BodyKey<'db>) -> Result<Arc<Built<'db>>, Refusal>;

    /// What `keep_shorts` got for this function. `None`: nothing yet.
    fn short(&self, of: &Instance<'db>) -> Option<Option<Arc<Short<'db>>>>;

    /// Whether `short` has an answer. For one who does not look at it.
    fn has_short(&self, of: &Instance<'db>) -> bool;

    /// Keeps short steps for the next one that calls these functions.
    ///
    /// WARNING: no other thread may see one of them before it sees all. Those
    /// that come together call each other in a circle, and one that finds only
    /// some of them would make the others in another way. For the same reason
    /// an edit of one makes all of them out of date.
    fn keep_shorts(&self, made: Vec<MadeShort<'db>>);

    /// Forgets the steps of a function that others only call, for ever or until
    /// its own code is made. Needed because those are the long ones: all of them
    /// take hundreds of MB.
    fn forget_steps(&self, _of: &Instance<'db>) {}

    /// Whether this is the first thread that asks. The others leave the
    /// function for later: it may be done by then.
    fn is_first_at_short(&self, of: &Instance<'db>) -> bool;

    /// Runs `work`, and adds to `reads` what of the project's source it looked
    /// at. That is then no part of what goes on around it.
    fn noting(&self, reads: &mut Reads, work: &mut dyn FnMut());
}

/// The machine code of one function.
#[derive(Clone, Debug)]
pub struct Made<'db> {
    pub function: Function,
    /// Constants, statics and tables the code reads. The same one can come
    /// with several functions: its name says that it is the same.
    pub data: Vec<Data>,
    pub needs: Vec<Need<'db>>,
    pub foreign: Vec<Foreign>,
    pub boxed: Vec<Boxed<'db>>,
    /// The functions it calls at one place alone, which is in no loop.
    pub once: Vec<Instance<'db>>,
    /// The types of its values that name a type or a trait of the project.
    pub holds: Vec<Ty<'db>>,
    /// The functions whose code is in it too: an edit of one changes it.
    pub copied: Vec<Instance<'db>>,
    /// None is in it, because there is no code for something in one of them.
    pub is_alone: bool,
    /// See `Lines::starts`.
    pub starts: Vec<Option<StartLine>>,
}

/// A value the code puts behind a `Box<dyn Trait>`, an `Rc<dyn Trait>` or the
/// like. From then on no type tells that the value is there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Boxed<'db> {
    pub ty: Ty<'db>,
    /// The trait, and the crate it is of. `None`: a `dyn Send`.
    pub of: Option<(Crate, String)>,
    /// The crate whose source puts it there. `None`: no source does.
    pub by: Option<Crate>,
}

/// Something live that the code, or its data, refers to by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Need<'db> {
    Code(Instance<'db>),
}

/// A function or a static of a C library that the code refers to by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Foreign {
    pub name: Name,
    /// Where source declares it.
    pub block: ExternBlockId,
}

/// Makes the function's machine code.
pub fn make<'db>(world: &World<'db>, target: &Target, bodies: &dyn Bodies<'db>, instance: Instance<'db>) -> Result<Made<'db>, Refusal> {
    let shorten = Shortener::new(world, bodies);
    let alone = || make_steps(world, target, bodies, instance, &shorten.alone(instance)?);
    let Some(short) = shorten.short(instance) else { return alone() };
    match make_steps(world, target, bodies, instance, &short.steps) {
        // Something in a function that was copied in. Alone it is only refused
        // when it is called.
        Err(_) if !short.copied.is_empty() => Ok(Made { is_alone: true, ..alone()? }),
        made => Ok(Made { copied: short.copied.clone(), ..made? }),
    }
}

/// Makes a function that says why the real one can't run. Its callers need not
/// know.
///
/// It takes no parameters, whatever the caller passes, and never returns. Needed
/// because Rinko may lack code for the type of one of them: without this function
/// the program would not start, although nobody calls it.
pub fn make_refused<'db>(world: &World<'db>, target: &Target, instance: Instance<'db>, why: &Refusal) -> Result<Made<'db>, Refusal> {
    let place: String = world.location(&instance, why.span).map(|at| format!(" ({}:{}:{})", at.file, at.line, at.column)).unwrap_or_default();
    let text: String = format!("`{}`: {why}{place}", world.shown_name(&instance));
    let returns: Ty<'db> = world.interner().default_types().types.unit;
    let signature = Signature { params: Vec::new(), returns, convention: Convention::Rust, takes_location: false, is_variadic: false };
    let steps = Steps {
        locals: Vec::new(),
        param_count: 0,
        blocks: vec![Block { steps: Vec::new(), end: End::Unreachable { why: Some(text.into()) }, end_span: Span::default(), end_at_panic: None }],
        flag_count: 0,
        closures: Vec::new(),
        cleanups: Vec::new(),
        copied: Vec::new(),
    };
    make_with(world, target, &NoBodies, instance, &signature, &steps)
}

/// The bits of a constant that is a number. `None`: it takes code to know.
pub(crate) fn number_of_constant<'db>(world: &World<'db>, bodies: &dyn Bodies<'db>, instance: &Instance<'db>) -> Option<u128> {
    let plain = plain::of_constant(world, bodies, instance).filter(|plain| plain.links.is_empty() && plain.bytes.len() <= 16)?;
    let mut bits: [u8; 16] = [0; 16];
    bits[..plain.bytes.len()].copy_from_slice(&plain.bytes);
    Some(u128::from_le_bytes(bits))
}

/// Whether a value of one type is the other one's in the same registers, or
/// both are in memory.
pub(crate) fn is_same_in_registers<'db>(world: &World<'db>, one: &TypeLayout<'db>, other: &TypeLayout<'db>) -> bool {
    let (one, other): (Shape, Shape) = (Shape::of(&one.layout, world.data_layout()), Shape::of(&other.layout, world.data_layout()));
    one == Shape::Memory || one.piece(0, other).is_some()
}

struct NoBodies;

impl<'db> Bodies<'db> for NoBodies {
    fn built(&self, _: BodyKey<'db>) -> Result<Arc<Built<'db>>, Refusal> {
        Err(Refusal::anywhere("a function without steps"))
    }

    fn short(&self, _: &Instance<'db>) -> Option<Option<Arc<Short<'db>>>> {
        None
    }

    fn has_short(&self, _: &Instance<'db>) -> bool {
        false
    }

    fn keep_shorts(&self, _: Vec<MadeShort<'db>>) {}

    fn is_first_at_short(&self, _: &Instance<'db>) -> bool {
        true
    }

    fn noting(&self, _: &mut Reads, work: &mut dyn FnMut()) {
        work();
    }
}

fn make_steps<'db>(world: &World<'db>, target: &Target, bodies: &dyn Bodies<'db>, instance: Instance<'db>, steps: &Steps<'db>) -> Result<Made<'db>, Refusal> {
    make_with(world, target, bodies, instance, &world.signature(&instance)?, steps)
}

fn make_with<'db>(world: &World<'db>, target: &Target, bodies: &dyn Bodies<'db>, instance: Instance<'db>, signature: &Signature<'db>, steps: &Steps<'db>) -> Result<Made<'db>, Refusal> {
    let passing: Passing<'db> = Passing::new(world, target, signature, &[])?;
    let checks = Checks::of(world, &instance, &steps.copied);
    let unrolled: Option<Unrolled<'db>> = shorten::unrolled(world, &checks, steps);
    let (steps, first_rare): (&Steps<'db>, usize) = unrolled.as_ref().map_or((steps, steps.blocks.len()), |unrolled| (&unrolled.steps, unrolled.first_rare));
    let mut context = Context::new();
    context.func = IrFunction::with_name_signature(UserFuncName::default(), passing.signature(target));
    let mut builder_context = FunctionBuilderContext::new();
    let mut make = Maker {
        world,
        target,
        bodies,
        instance,
        steps,
        first_rare,
        bcx: FunctionBuilder::new(&mut context.func, &mut builder_context),
        locals: Vec::with_capacity(steps.locals.len()),
        flags: Vec::new(),
        wide: Default::default(),
        blocks: Vec::new(),
        is_rare: false,
        is_reached: Vec::new(),
        caller: None,
        stop_byte: None,
        checks,
        span: Span::default(),
        lines: Lines::default(),
        links: Links::default(),
        cleanups: Default::default(),
        constant_names: Default::default(),
    };
    make.find_lines();
    make.body(&passing).map_err(|why| make.at_span(why))?;
    let Maker { bcx, links, mut lines, cleanups, .. } = make;
    let starts: Vec<Option<StartLine>> = std::mem::take(&mut lines.starts);
    bcx.finalize(target.config);
    let function: Function = finish::finish(target, &mut context, world.name(&instance), cleanups.drops, lines)?;
    let mut holds: Vec<Ty<'db>> = Vec::new();
    for local in &steps.locals {
        if !holds.contains(&local.ty) && world.names_live_type(local.ty) {
            holds.push(local.ty);
        }
    }
    let once: Vec<Instance<'db>> = called_once(steps, &links);
    Ok(Made { function, data: links.data, needs: links.needs, foreign: links.foreign, boxed: links.boxed, once, holds, copied: Vec::new(), is_alone: false, starts })
}

fn called_once<'db>(steps: &Steps<'db>, links: &Links<'db>) -> Vec<Instance<'db>> {
    let mut found: Vec<Instance<'db>> = Vec::new();
    for (at, block) in steps.blocks.iter().enumerate() {
        if let End::Call(Call { what: Callee::Known(resolved), .. }) = &block.end
            && let Resolved::Made(instance) = &**resolved
            && links.is_named_once(instance)
            && !is_in_loop(steps, BlockId(at as u32))
        {
            found.push(*instance);
        }
    }
    found
}
