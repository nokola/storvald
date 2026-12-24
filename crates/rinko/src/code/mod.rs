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
mod written;

use std::sync::Arc;

use base_db::Crate;
use cranelift_codegen::Context;
use cranelift_codegen::ir::{Function as IrFunction, UserFuncName};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use rinko_player::message::{Data, Function};
use rustc_type_ir::inherent::IntoKind;

use crate::refusal::Refusal;
use crate::steps::{Block, Built, End, Local, Span, Steps};
use crate::world::{BodyKey, Instance, LineTable, Signature, What, World};
use maker::{Links, Maker};
use pass::Passing;

pub use target::{Options, Speed, Target};

/// Finds the steps of another function.
///
/// Needed for constants: a simple one is worked out where it is used.
pub trait Bodies<'db> {
    /// `None`: it can't be run. Whoever uses it finds out why when it asks for
    /// that function itself.
    fn built(&self, of: BodyKey<'db>) -> Option<Arc<Built<'db>>>;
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
    match (instance.what, body) {
        (What::Promoted { index, .. }, Some(body)) => {
            let steps: &Steps<'db> = body.promoted.get(index as usize).ok_or_else(|| Refusal::anywhere("a borrowed constant that is not there"))?;
            make_steps(world, target, bodies, instance, steps, false)
        }
        (What::Drop(ty), Some(Built { coroutine: Some(coroutine), .. })) => {
            // Its steps name the parameters of the function around the block.
            let args: GenericArgs<'db> = match ty.kind() {
                TyKind::Coroutine(_, args) => args,
                _ => instance.args,
            };
            make_steps(world, target, bodies, Instance { args, ..instance }, &coroutine.at_drop, false)
        }
        (_, Some(body)) => make_steps(world, target, bodies, instance, &body.steps, false),
        (_, None) => make_steps(world, target, bodies, instance, &written::steps(world, &instance)?, true),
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
    };
    make_steps(world, target, &NoBodies, instance, &steps, true)
}

struct NoBodies;

impl<'db> Bodies<'db> for NoBodies {
    fn built(&self, _: BodyKey<'db>) -> Option<Arc<Built<'db>>> {
        None
    }
}

fn make_steps<'db>(world: &World<'db>, target: &Target, bodies: &dyn Bodies<'db>, instance: Instance<'db>, steps: &Steps<'db>, is_written: bool) -> Result<Made<'db>, Refusal> {
    let signature: Signature<'db> = world.signature(&instance)?;
    let passing: Passing<'db> = Passing::new(world, target, &signature, &[])?;
    let checks_overflow: bool = world.checks_overflow(&instance);
    let mut context = Context::new();
    context.func = IrFunction::with_name_signature(UserFuncName::default(), passing.signature(target)?);
    let mut builder_context = FunctionBuilderContext::new();
    let mut make = Maker {
        world,
        target,
        bodies,
        instance,
        args: if is_written { GenericArgs::empty() } else { instance.args },
        steps,
        bcx: FunctionBuilder::new(&mut context.func, &mut builder_context),
        locals: Vec::with_capacity(steps.locals.len()),
        flags: Vec::new(),
        blocks: Vec::new(),
        is_reached: Vec::new(),
        caller: None,
        stop_byte: None,
        is_written,
        checks_overflow,
        span: Span::default(),
        links: Links::default(),
        filled: Default::default(),
        cleanups: Default::default(),
        constant_names: Default::default(),
    };
    make.body(&passing).map_err(|why| make.at_span(why))?;
    let lines: Option<LineTable> = if make.is_live() { world.line_table(&instance) } else { None };
    let Maker { bcx, links, cleanups, .. } = make;
    bcx.finalize(target.config);
    let function: Function = finish::finish(target, &mut context, world.name(&instance), cleanups.drops, lines.as_ref())?;
    Ok(Made { function, data: links.data, needs: links.needs, boxed: links.boxed })
}
