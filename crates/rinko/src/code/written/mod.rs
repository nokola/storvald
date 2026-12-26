//! Functions that no source has, written as steps: what drops a value, what
//! `#[derive(…)]` makes, and the small ones between two ways to call.
//!
//! Steps and not machine code, so that all of them go the one way through
//! `code` that is tested anyway.

mod derived;
mod drop;
mod fields;
mod shims;
mod writer;

use hir_ty::next_solver::Ty;

use crate::refusal::Refusal;
use crate::steps::Steps;
use crate::world::{Instance, Signature, What, World};
use writer::Writer;

/// The function's steps, with every type in them known.
pub(crate) fn steps<'db>(world: &World<'db>, instance: &Instance<'db>) -> Result<Steps<'db>, Refusal> {
    let signature: Signature<'db> = world.signature(instance)?;
    let mut write = Writer::new(world, &signature.params, signature.returns);
    let types: &[Ty<'db>] = &signature.params;
    match instance.what {
        What::Drop(ty) => write.drop_of(ty)?,
        What::DropParts(ty) => write.drop_parts(ty)?,
        What::PutInPlace(_) => write.put_in_place(),
        What::Clone(ty) => write.clone_of(ty)?,
        What::Derived { id, method } => write.derived(id, method, instance.args, types)?,
        What::Constructor(variant) => write.constructor(variant, signature.returns, types.len()),
        What::CallThroughPointer(by) => write.call_through_pointer(by)?,
        What::ClosureByValue(_) => write.closure_by_value(types)?,
        What::CallThroughTable { id, .. } | What::WithoutLocation(id) => write.call_as_is(id, instance.args),
        What::SelfByAddress(id) => write.self_by_address(id, instance.args),
        What::Main(id) => write.main(id, instance.args)?,
        What::BeforeMain(program) => write.before_main(program)?,
        What::Allocator(id) => write.allocator(id)?,
        What::Function(_) | What::Closure(_) | What::Poll(_) | What::Const(_) | What::Static(_) | What::Promoted { .. } => {
            return Err(Refusal::anywhere(format!("`{}`: a function without its steps", world.shown_name(instance))));
        }
    }
    Ok(write.finish())
}
