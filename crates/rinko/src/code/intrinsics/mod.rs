//! The functions of `core` that have no source: the compiler writes their code
//! where they are called.
//!
//! One that is not here and has a body in `core` is called like any other
//! function. One without a body is refused.
//!
//! Follows `intrinsics/` of rustc_codegen_cranelift (MIT or Apache-2.0).

mod aarch64;
mod atomics;
mod bits;
mod control;
mod floats;
mod lanes;
mod memory;
mod pointers;
mod questions;
mod vectors;
mod x86;

use cranelift_codegen::ir::{Opcode, Value};
use hir_ty::next_solver::{GenericArgs, Ty};

use super::call::Argument;
use super::held::Held;
use super::maker::{Done, Maker};
use super::spot::Spot;
use crate::world::{Instance, TypeLayout};

/// What came of a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Did {
    It,
    /// The block is over too.
    End,
    /// Not known here.
    Not,
}

/// One call of an intrinsic.
pub(crate) struct Ask<'a, 'db> {
    pub name: &'a str,
    pub types: GenericArgs<'db>,
    pub args: &'a [Argument<'db>],
    pub to: &'a Spot<'db>,
}

impl<'db> Maker<'_, 'db> {
    pub fn intrinsic(&mut self, name: &str, instance: &Instance<'db>, args: &[Argument<'db>], to: &Spot<'db>) -> Done<Did> {
        let ask = Ask { name, types: instance.args, args, to };
        if name.starts_with("simd_") {
            return self.vector_intrinsic(&ask);
        }
        if name.starts_with("atomic_") {
            return self.atomic(&ask);
        }
        let parts: [fn(&mut Self, &Ask<'_, 'db>) -> Done<Did>; 6] = [Self::about_control, Self::about_memory, Self::about_pointers, Self::about_types, Self::about_bits, Self::about_floats];
        for part in parts {
            match part(self, &ask)? {
                Did::Not => {}
                did => return Ok(did),
            }
        }
        Ok(Did::Not)
    }

    /// One that `core::arch` asks for by LLVM's name.
    pub fn vector_instruction(&mut self, name: &str, args: &[Argument<'db>], to: &Spot<'db>) -> Done<()> {
        let held: Vec<Held<'db>> = args.iter().map(|arg| arg.held.clone()).collect();
        let known: Option<()> = if let Some(short) = name.strip_prefix("llvm.x86.") {
            self.x86_instruction(short, &held, to)?
        } else if let Some(short) = name.strip_prefix("llvm.aarch64.") {
            self.aarch64_instruction(short, &held, to)?
        } else {
            // A hint: slower without it, but right.
            name.starts_with("llvm.prefetch.").then_some(())
        };
        known.ok_or_else(|| self.refuse(format!("the instruction `{name}`")))
    }

    fn asked_type(&self, ask: &Ask<'_, 'db>, index: usize) -> Done<Ty<'db>> {
        ask.types.as_slice().get(index).and_then(|arg| arg.ty()).ok_or_else(|| self.refuse(format!("`{}` with other types", ask.name)))
    }

    fn asked_layout(&self, ask: &Ask<'_, 'db>, index: usize) -> Done<TypeLayout<'db>> {
        let ty: Ty<'db> = self.asked_type(ask, index)?;
        self.world.layout(ty).map_err(|why| self.at_span(why))
    }

    fn asked_held(&self, ask: &Ask<'_, 'db>, index: usize) -> Done<Held<'db>> {
        ask.args.get(index).map(|arg| arg.held.clone()).ok_or_else(|| self.refuse(format!("`{}` with other arguments", ask.name)))
    }

    /// An argument in one register.
    fn asked_one(&mut self, ask: &Ask<'_, 'db>, index: usize) -> Done<Value> {
        let held: Held<'db> = self.asked_held(ask, index)?;
        self.one(&held)
    }

    fn give(&mut self, ask: &Ask<'_, 'db>, value: Value) -> Done<Did> {
        self.store(ask.to, &Held::one(value, ask.to.of.clone()))?;
        Ok(Did::It)
    }

    fn give_usize(&mut self, ask: &Ask<'_, 'db>, value: u64) -> Done<Did> {
        let value: Value = self.usize(value);
        self.give(ask, value)
    }

    fn give_bool(&mut self, ask: &Ask<'_, 'db>, value: bool) -> Done<Did> {
        let value: Value = self.bool(value);
        self.give(ask, value)
    }

    /// The bits of a number up to 64 bits, when the code has it as it is.
    pub fn known_number(&self, value: Value) -> Option<u128> {
        let made_by = self.bcx.func.dfg.value_def(self.bcx.func.dfg.resolve_aliases(value)).inst()?;
        match self.bcx.func.dfg.insts[made_by] {
            cranelift_codegen::ir::InstructionData::UnaryImm { opcode: Opcode::Iconst, imm } => Some(imm.bits() as u64 as u128 & (u128::MAX >> (128 - self.type_of(value).bits()))),
            _ => None,
        }
    }
}
