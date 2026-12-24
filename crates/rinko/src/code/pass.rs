//! How a function takes its parameters and gives back what it returns: in
//! which registers, or behind an address.
//!
//! Follows `rustc_target::callconv` and `rustc_ty_utils::abi` (MIT or
//! Apache-2.0). It has to be the same to the letter: live code and code from
//! rustc call each other directly.

use cranelift_codegen::ir::{AbiParam, ArgumentPurpose, Signature as IrSignature, Type, types};
use hir_ty::next_solver::Ty;
use rustc_layout::{BackendRepr, Integer, Primitive, Scalar};
use smallvec::{SmallVec, smallvec};

use super::c_rules;
use super::shape::{Shape, type_of};
use super::target::Target;
use crate::refusal::Refusal;
use crate::world::{Convention, Signature, TypeLayout, World};

/// A register with the bytes from this place in the value on.
pub(crate) type PieceAt = (u32, AbiParam);

#[derive(Clone, Debug)]
pub(crate) enum Pass {
    /// It has no bytes.
    Nothing,
    One(AbiParam),
    Two(AbiParam, AbiParam),
    /// Cut into registers without regard to its fields.
    Pieces(SmallVec<[PieceAt; 2]>),
    /// The caller has it in memory that is the function's from then on, or
    /// gives memory for what comes back.
    Address(AbiParam),
    /// The same with a length or a table: a `dyn FnOnce()` by itself.
    WideAddress(AbiParam),
    /// On the stack itself, with this many bytes.
    Stack(AbiParam),
}

/// A function's parameters one by one, as machine code passes them.
#[derive(Clone, Debug)]
pub(crate) struct Passing<'db> {
    pub params: Vec<(TypeLayout<'db>, Pass)>,
    pub returns: (TypeLayout<'db>, Pass),
    /// Whether the last parameter in the steps is a tuple, and each of its
    /// items is one of `params`.
    pub has_spread_tuple: bool,
    pub takes_location: bool,
    /// `params` from here on are those behind `...`.
    fixed_count: Option<usize>,
}

impl<'db> Passing<'db> {
    /// `extra`: the arguments behind `...`.
    pub fn new(world: &World<'db>, target: &Target, signature: &Signature<'db>, extra: &[Ty<'db>]) -> Result<Passing<'db>, Refusal> {
        let is_rust: bool = matches!(signature.convention, Convention::Rust | Convention::RustCall);
        let tuple = match signature.convention {
            Convention::RustCall => signature.params.last().and_then(|last| last.as_tuple()),
            _ => None,
        };
        let plain: &[Ty<'db>] = &signature.params[..signature.params.len() - usize::from(tuple.is_some())];
        let spread: &[Ty<'db>] = tuple.map_or(&[], |items| items.as_slice());
        let types = plain.iter().chain(spread).chain(extra);
        let layouts: Vec<TypeLayout<'db>> = types.map(|ty| world.layout(*ty)).collect::<Result<_, _>>()?;
        let returned: TypeLayout<'db> = world.layout(signature.returns)?;
        let (params, returns): (Vec<Pass>, Pass) = match is_rust {
            true => (layouts.iter().map(|of| rust_pass(world, target, of, false)).collect::<Result<_, _>>()?, rust_pass(world, target, &returned, true)?),
            false => c_rules::passes(world, target, &layouts, &returned)?,
        };
        Ok(Passing {
            params: layouts.into_iter().zip(params).collect(),
            returns: (returned, returns),
            has_spread_tuple: tuple.is_some(),
            takes_location: signature.takes_location,
            fixed_count: signature.is_variadic.then_some(plain.len()),
        })
    }

    /// Makes the first parameter a plain address: what a function called
    /// through a table gets of `&dyn Shape`.
    pub fn with_thin_first(mut self, target: &Target) -> Passing<'db> {
        if let Some((_, first)) = self.params.first_mut() {
            *first = Pass::One(AbiParam::new(target.pointer));
        }
        self
    }

    pub fn signature(&self, target: &Target) -> IrSignature {
        self.signature_with(&self.params, target)
    }

    /// Without what is behind `...`.
    pub fn signature_before_dots(&self, target: &Target) -> IrSignature {
        self.signature_with(&self.params[..self.fixed_count.unwrap_or(self.params.len())], target)
    }

    fn signature_with(&self, params: &[(TypeLayout<'db>, Pass)], target: &Target) -> IrSignature {
        let mut signature = IrSignature::new(target.call_conv());
        self.returns.1.add_return_to(&mut signature);
        for (_, pass) in params {
            pass.add_to(&mut signature);
        }
        if self.takes_location {
            signature.params.push(AbiParam::new(target.pointer));
        }
        signature
    }

    pub fn is_variadic(&self) -> bool {
        self.fixed_count.is_some()
    }
}

impl Pass {
    pub fn add_to(&self, signature: &mut IrSignature) {
        match self {
            Pass::Nothing => {}
            Pass::One(one) | Pass::Address(one) | Pass::Stack(one) => signature.params.push(*one),
            Pass::Two(first, second) => signature.params.extend([*first, *second]),
            Pass::Pieces(pieces) => signature.params.extend(pieces.iter().map(|(_, one)| *one)),
            Pass::WideAddress(address) => signature.params.extend([*address, *address]),
        }
    }

    fn add_return_to(&self, signature: &mut IrSignature) {
        match self {
            Pass::Nothing => {}
            Pass::One(one) => signature.returns.push(*one),
            Pass::Two(first, second) => signature.returns.extend([*first, *second]),
            Pass::Pieces(pieces) => signature.returns.extend(pieces.iter().map(|(_, one)| *one)),
            Pass::Address(address) | Pass::WideAddress(address) | Pass::Stack(address) => {
                signature.params.insert(0, AbiParam { purpose: ArgumentPurpose::StructReturn, ..*address });
            }
        }
    }
}

/// Rust's own convention (`FnAbi::adjust_for_rust_abi`).
fn rust_pass<'db>(world: &World<'db>, target: &Target, of: &TypeLayout<'db>, is_returned: bool) -> Result<Pass, Refusal> {
    let data_layout = world.data_layout();
    let pointer_bytes: u64 = data_layout.pointer_size().bytes();
    let size: u64 = of.size_bytes();
    let address = AbiParam::new(target.pointer);
    let is_vector: bool = matches!(of.repr(), BackendRepr::SimdVector { .. });
    if of.has_no_bytes() {
        return Ok(Pass::Nothing);
    }
    // What does not fit in two registers comes back through memory.
    if is_returned && !is_vector && size > 2 * pointer_bytes {
        return Ok(Pass::Address(address));
    }
    Ok(match of.repr() {
        BackendRepr::Scalar(one) => Pass::One(with_bool_extended(one, type_of(one, data_layout))),
        BackendRepr::ScalarPair { a: first, b: second, .. } => Pass::Two(with_bool_extended(first, type_of(first, data_layout)), with_bool_extended(second, type_of(second, data_layout))),
        BackendRepr::SimdVector { .. } => match (Shape::of(&of.layout, data_layout), target.is_x64()) {
            (Shape::One(vector), true) => Pass::One(AbiParam::new(vector)),
            _ => Pass::Address(address),
        },
        BackendRepr::SimdScalableVector { .. } => return Err(Refusal::anywhere("vectors without a fixed size")),
        BackendRepr::Memory { sized: false } => match world.is_wide_behind_pointer(of.ty)? {
            true => Pass::WideAddress(address),
            false => Pass::Address(address),
        },
        BackendRepr::Memory { sized: true } if size <= pointer_bytes => Pass::Pieces(smallvec![(0, AbiParam::new(int_of_size(size)))]),
        BackendRepr::Memory { sized: true } => Pass::Address(address),
    })
}

fn with_bool_extended(scalar: Scalar, ty: Type) -> AbiParam {
    match scalar.is_bool() {
        true => AbiParam::new(ty).uext(),
        false => AbiParam::new(ty),
    }
}

/// The register a value of so many bytes goes into.
pub(crate) fn int_of_size(bytes: u64) -> Type {
    match bytes {
        1 => types::I8,
        2 => types::I16,
        3..=4 => types::I32,
        5..=8 => types::I64,
        _ => types::I128,
    }
}

/// A number shorter than 32 bits is made longer by the caller, where a
/// platform's C asks for it.
pub(crate) fn extended_to_32(scalar: Scalar, ty: Type) -> AbiParam {
    match scalar.primitive() {
        Primitive::Int(Integer::I8 | Integer::I16, true) => AbiParam::new(ty).sext(),
        Primitive::Int(Integer::I8 | Integer::I16, false) => AbiParam::new(ty).uext(),
        _ => AbiParam::new(ty),
    }
}
