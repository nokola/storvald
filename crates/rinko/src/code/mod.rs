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
use hir_ty::next_solver::{GenericArgs, Ty};
use rinko_player::message::{Data, Function};

use crate::refusal::Refusal;
use crate::shorten::{Checks, Short, Shortener, own_steps};
use crate::steps::{Block, Built, End, Local, Span, Steps};
use crate::world::{BodyKey, Instance, Signature, TypeLayout, World};
use lines::Lines;
use maker::{Links, Maker};
use pass::Passing;
use shape::Shape;

pub(crate) use fold::{calculated, cast_number};
pub use panic::is_location;
pub use target::{Options, Target};

/// Finds the steps of another function.
///
/// Needed for constants, where a simple one is worked out where it is used,
/// and for small functions, which are copied into those that call them.
pub trait Bodies<'db> {
    /// `None`: it can't be run. Whoever uses it finds out why when it asks for
    /// that function itself.
    fn built(&self, of: BodyKey<'db>) -> Option<Arc<Built<'db>>>;

    /// What `make_short` returned for this function. `None`: nobody asked yet.
    fn short(&self, of: &Instance<'db>) -> Option<Option<Arc<Short<'db>>>>;

    /// Makes a function's short steps, and keeps them for the next one that
    /// calls it. `None`: it has none.
    ///
    /// WARNING: without that each function is made anew for each of its
    /// callers, with all that it calls.
    fn make_short(&self, of: Instance<'db>, make: &mut dyn FnMut() -> Option<Short<'db>>) -> Option<Arc<Short<'db>>>;

    /// Forgets the steps of a function that others only call, for ever or until
    /// its own code is made. Needed because those are the long ones: all of them
    /// take hundreds of MB.
    fn forget_steps(&self, _of: &Instance<'db>) {}

    /// Whether this is the first thread that asks. The others leave the
    /// function for later: it may be done by then.
    fn is_first_at_short(&self, _of: &Instance<'db>) -> bool {
        false
    }
}

/// The machine code of one function.
#[derive(Clone, Debug)]
pub struct Made<'db> {
    pub function: Function,
    /// Constants, statics and tables the code reads. The same one can come
    /// with several functions: its name says that it is the same.
    pub data: Vec<Data>,
    pub needs: Vec<Need<'db>>,
    pub boxed: Vec<Boxed<'db>>,
    /// The functions whose code is in it too: an edit of one changes it.
    pub copied: Vec<Instance<'db>>,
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

/// Makes the function's machine code. `body`: `None` for what no source has.
///
/// Of a borrowed constant (`What::Promoted`) `body` is the function's that has
/// it.
pub fn make<'db>(world: &World<'db>, target: &Target, bodies: &dyn Bodies<'db>, instance: Instance<'db>, body: Option<&Built<'db>>) -> Result<Made<'db>, Refusal> {
    let shorten = Shortener::new(world, bodies);
    let written: Steps<'db>;
    let (steps, args): (&Steps<'db>, GenericArgs<'db>) = match body {
        Some(body) => own_steps(&instance, body)?,
        None => {
            written = written::steps(world, &instance)?;
            (&written, GenericArgs::empty())
        }
    };
    let short: Arc<Short<'db>> = match bodies.short(&instance).flatten() {
        Some(known) => known,
        None => {
            let mut why: Option<Refusal> = None;
            let short = bodies.make_short(instance, &mut || shorten.short(instance, steps, args, true).map_err(|refusal| why = Some(refusal)).ok());
            short.ok_or_else(|| why.unwrap_or_else(|| Refusal::anywhere("a function whose steps are lost")))?
        }
    };
    match make_steps(world, target, bodies, instance, &short.steps) {
        // Something in a function that was copied in. Alone it is only refused
        // when it is called.
        Err(_) if !short.copied.is_empty() => make_steps(world, target, bodies, instance, &shorten.short(instance, steps, args, false)?.steps),
        made => Ok(Made { copied: short.copied.clone(), ..made? }),
    }
}

/// Makes a function that says why the real one can't run. It has the same
/// type, so its callers need not know.
pub fn make_refused<'db>(world: &World<'db>, target: &Target, instance: Instance<'db>, why: &Refusal) -> Result<Made<'db>, Refusal> {
    let place: String = world.location(&instance, why.span).map(|at| format!(" ({}:{}:{})", at.file, at.line, at.column)).unwrap_or_default();
    let text: String = format!("`{}`: {why}{place}", world.name(&instance));
    let signature: Signature<'db> = world.signature(&instance)?;
    let types = std::iter::once(signature.returns).chain(signature.params.iter().copied());
    let steps = Steps {
        locals: types.map(|ty| Local { ty, name: None }).collect(),
        param_count: signature.params.len(),
        blocks: vec![Block { steps: Vec::new(), end: End::Unreachable { why: Some(text.into()) }, end_span: Span::default(), end_at_panic: None }],
        flag_count: 0,
        closures: Vec::new(),
        cleanups: Vec::new(),
        scopes: Vec::new(),
    };
    make_steps(world, target, &NoBodies, instance, &steps)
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
    fn built(&self, _: BodyKey<'db>) -> Option<Arc<Built<'db>>> {
        None
    }

    fn short(&self, _: &Instance<'db>) -> Option<Option<Arc<Short<'db>>>> {
        None
    }

    fn make_short(&self, _: Instance<'db>, make: &mut dyn FnMut() -> Option<Short<'db>>) -> Option<Arc<Short<'db>>> {
        make().map(Arc::new)
    }
}

fn make_steps<'db>(world: &World<'db>, target: &Target, bodies: &dyn Bodies<'db>, instance: Instance<'db>, steps: &Steps<'db>) -> Result<Made<'db>, Refusal> {
    let signature: Signature<'db> = world.signature(&instance)?;
    let passing: Passing<'db> = Passing::new(world, target, &signature, &[])?;
    let mut context = Context::new();
    context.func = IrFunction::with_name_signature(UserFuncName::default(), passing.signature(target)?);
    let mut builder_context = FunctionBuilderContext::new();
    let mut make = Maker {
        world,
        target,
        bodies,
        instance,
        steps,
        bcx: FunctionBuilder::new(&mut context.func, &mut builder_context),
        locals: Vec::with_capacity(steps.locals.len()),
        flags: Vec::new(),
        blocks: Vec::new(),
        is_reached: Vec::new(),
        caller: None,
        stop_byte: None,
        checks: Checks::of(world, &instance, &steps.scopes),
        span: Span::default(),
        lines: Lines::default(),
        links: Links::default(),
        cleanups: Default::default(),
        constant_names: Default::default(),
    };
    make.find_lines();
    make.body(&passing).map_err(|why| make.at_span(why))?;
    let Maker { bcx, links, lines, cleanups, .. } = make;
    bcx.finalize(target.config);
    let function: Function = finish::finish(target, &mut context, world.name(&instance), cleanups.drops, lines)?;
    Ok(Made { function, data: links.data, needs: links.needs, boxed: links.boxed, copied: Vec::new() })
}
