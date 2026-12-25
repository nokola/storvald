//! Calls, and what a function does with its own parameters.
//!
//! Follows `abi/` of rustc_codegen_cranelift (MIT or Apache-2.0).

use cranelift_codegen::ir::{self, AbiParam, ArgumentPurpose, FuncRef, InstBuilder, MemFlagsData, SigRef, Signature as IrSignature, Value, types};
use hir_def::FunctionId;
use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use rinko_player::message;
use rustc_type_ir::inherent::IntoKind;

use super::held::{Form, Held};
use super::maker::{Done, Maker};
use super::pass::{Pass, Passing};
use super::pointer::Pointer;
use super::shape::Shape;
use super::spot::{Spot, SpotForm};
use super::target::CRules;
use crate::steps::{Call, Callee, Operand};
use crate::world::{Convention, Instance, Resolved, Signature, TypeLayout};

/// A value on its way into a call.
#[derive(Clone)]
pub(crate) struct Argument<'db> {
    pub held: Held<'db>,
    /// The caller is done with it: the function may have the caller's own
    /// memory.
    pub is_moved: bool,
}

/// What is called.
enum Code {
    Named(message::Target),
    At(Value),
}

/// The player's own functions stand in for the ones rustc makes for each
/// program that allocates.
pub(crate) fn foreign_name(name: &str) -> &str {
    match name {
        "__rust_alloc" => "rinko_alloc",
        "__rust_alloc_zeroed" => "rinko_alloc_zeroed",
        "__rust_dealloc" => "rinko_dealloc",
        "__rust_realloc" => "rinko_realloc",
        _ => name,
    }
}

impl<'db> Maker<'_, 'db> {
    /// Ends the block.
    pub fn call(&mut self, call: &Call<'db>) -> Done<()> {
        if self.call_in_place(call)? {
            return Ok(());
        }
        match call.then {
            Some(then) => self.go_to(then),
            None => self.trap(),
        }
        Ok(())
    }

    /// Whether the block is over: what was called never comes back, and said
    /// so itself.
    pub fn call_in_place(&mut self, call: &Call<'db>) -> Done<bool> {
        let to: Spot<'db> = self.spot(&call.to)?;
        let mut args: Vec<Argument<'db>> = Vec::with_capacity(call.args.len());
        for arg in &call.args {
            args.push(Argument { held: self.operand(arg)?, is_moved: matches!(arg, Operand::Move(_)) });
        }
        match &call.what {
            Callee::Pointer(function) => {
                let function: Held<'db> = self.operand(function)?;
                self.call_pointer(&function, args, &to).map(|()| false)
            }
            Callee::Known(resolved) => self.call_resolved(resolved, args, &to),
            Callee::Function { .. } => Err(self.refuse("a call of a function that is not known yet")),
        }
    }

    /// As `call_in_place`.
    pub fn call_resolved(&mut self, resolved: &Resolved<'db>, args: Vec<Argument<'db>>, to: &Spot<'db>) -> Done<bool> {
        match resolved {
            Resolved::Nothing => Ok(false),
            Resolved::Intrinsic { name, instance, fallback } => match self.intrinsic(name, instance, &args, to)? {
                super::intrinsics::Did::It => Ok(false),
                super::intrinsics::Did::End => Ok(true),
                super::intrinsics::Did::Not if *fallback => {
                    let code = Code::Named(self.callable(resolved)?);
                    self.call_code(code, instance, args, to).map(|()| false)
                }
                super::intrinsics::Did::Not => Err(self.refuse(format!("the intrinsic `{name}`"))),
            },
            Resolved::Foreign { name, .. } if name.starts_with("llvm.") => self.vector_instruction(name, &args, to).map(|()| false),
            // Tells the linker something. There is none here.
            Resolved::Foreign { name, .. } if name == "__rust_no_alloc_shim_is_unstable_v2" => Ok(false),
            Resolved::Made(instance) | Resolved::Compiled { instance, .. } | Resolved::Foreign { instance, .. } => {
                let code = Code::Named(self.callable(resolved)?);
                self.call_code(code, instance, args, to).map(|()| false)
            }
            Resolved::ThroughTable { index, instance } => self.call_through_table(*index, instance, args, to).map(|()| false),
        }
    }

    fn call_code(&mut self, code: Code, instance: &Instance<'db>, args: Vec<Argument<'db>>, to: &Spot<'db>) -> Done<()> {
        let signature: Signature<'db> = self.world.signature(instance).map_err(|why| self.at_span(why))?;
        let args: Vec<Argument<'db>> = self.one_by_one(&signature, args)?;
        let passing: Passing<'db> = self.passing(&signature, &args)?;
        self.call_with(code, &passing, args, to)
    }

    /// The function's parameters as machine code passes them. `args`: for a C
    /// function with `...`, what this call has there.
    fn passing(&self, signature: &Signature<'db>, args: &[Argument<'db>]) -> Done<Passing<'db>> {
        let extra: Vec<Ty<'db>> = match signature.is_variadic {
            true => args.iter().skip(signature.params.len()).map(|arg| arg.held.of.ty).collect(),
            false => Vec::new(),
        };
        Passing::new(self.world, self.target, signature, &extra).map_err(|why| self.at_span(why))
    }

    /// Takes the tuple apart that a call of the `Fn` traits has as its last
    /// argument.
    fn one_by_one(&mut self, signature: &Signature<'db>, mut args: Vec<Argument<'db>>) -> Done<Vec<Argument<'db>>> {
        if signature.convention != Convention::RustCall {
            return Ok(args);
        }
        let Some(tuple) = args.pop() else { return Ok(args) };
        let TyKind::Tuple(items) = tuple.held.of.ty.kind() else {
            args.push(tuple);
            return Ok(args);
        };
        for field in 0..items.as_slice().len() as u32 {
            args.push(Argument { held: self.field(&tuple.held, field)?, is_moved: tuple.is_moved });
        }
        Ok(args)
    }

    fn call_pointer(&mut self, function: &Held<'db>, args: Vec<Argument<'db>>, to: &Spot<'db>) -> Done<()> {
        let address: Value = self.one(function)?;
        let signature: Signature<'db> = self.signature_of_pointer(function.of.ty)?;
        let passing: Passing<'db> = self.passing(&signature, &args)?;
        self.call_with(Code::At(address), &passing, args, to)
    }

    fn signature_of_pointer(&mut self, ty: Ty<'db>) -> Done<Signature<'db>> {
        let none = || self.refuse(format!("a call of `{}`", self.world.type_name(ty)));
        let declared = ty.callable_sig(self.world.interner()).ok_or_else(none)?.skip_binder();
        let filled = self.world.fill(declared.inputs_and_output, GenericArgs::empty()).map_err(|why| self.at_span(why))?;
        let (returns, params) = filled.as_slice().split_last().ok_or_else(none)?;
        Ok(Signature { params: params.to_vec(), returns: *returns, convention: self.world.convention(declared.abi()), takes_location: false, is_variadic: declared.c_variadic() })
    }

    /// The first argument is a `dyn` value behind a pointer, or for a
    /// `Box<dyn FnOnce()>` the value itself, wherever it is.
    fn call_through_table(&mut self, index: usize, instance: &Instance<'db>, args: Vec<Argument<'db>>, to: &Spot<'db>) -> Done<()> {
        let signature: Signature<'db> = self.world.signature(instance).map_err(|why| self.at_span(why))?;
        let mut args: Vec<Argument<'db>> = self.one_by_one(&signature, args)?;
        let passing: Passing<'db> = self.passing(&signature, &args)?.with_thin_first(self.target);
        let first: &mut Argument<'db> = args.first_mut().ok_or_else(|| self.refuse("a call through a table without `self`"))?;
        let (address, table): (Value, Value) = match (first.held.form, self.shape(&first.held.of)) {
            (Form::AtWide(at, table), _) => (at.address(self), table),
            (_, Shape::Two(..)) => {
                let held: Held<'db> = first.held.clone();
                self.two(&held)?
            }
            _ => return Err(self.refuse_type("a call through a table with `self` as", &first.held.of)),
        };
        first.held.form = Form::One(address);
        let function: Value = self.table_entry(table, index);
        self.call_with(Code::At(function), &passing, args, to)
    }

    fn call_with(&mut self, code: Code, passing: &Passing<'db>, args: Vec<Argument<'db>>, to: &Spot<'db>) -> Done<()> {
        if args.len() != passing.params.len() {
            return Err(self.refuse(format!("a call with {} arguments of a function with {}", args.len(), passing.params.len())));
        }
        let mut values: Vec<Value> = Vec::with_capacity(args.len() + 2);
        let (returned, returns) = &passing.returns;
        let mut space: Option<Pointer> = None;
        if let Pass::Address(_) = returns {
            // The function writes right to where the value goes, unless it is
            // still read from there.
            let at: Pointer = match to.form {
                SpotForm::At(at) if !args.iter().any(|arg| is_in_same_memory(&arg.held, at)) => at,
                _ => {
                    let own: Pointer = self.stack_space(returned.size_bytes(), returned.align_bytes())?;
                    space = Some(own);
                    own
                }
            };
            values.push(at.address(self));
        }
        for (arg, (of, pass)) in args.iter().zip(&passing.params) {
            self.push_argument(arg, of, pass, &mut values)?;
        }
        if passing.takes_location {
            values.push(self.location_here()?);
        }
        let (code, signature): (Code, IrSignature) = match (passing.is_variadic(), self.target.rules) {
            (true, CRules::AppleArm64) => (code, self.put_on_stack(passing.signature_before_dots(self.target), &mut values)?),
            (true, CRules::WindowsX64) => {
                let count: usize = passing.signature_before_dots(self.target).params.len();
                (code, self.put_in_registers_for_numbers(count, passing.signature(self.target), &mut values))
            }
            (true, CRules::SystemVX64) if values.iter().any(|value| self.type_of(*value).is_float()) => self.count_floats(code, passing.signature(self.target), &mut values)?,
            _ => (code, passing.signature(self.target)),
        };
        let results: Vec<Value> = self.emit_call(code, &signature, &values)?;
        if let Some(space) = space {
            return self.store(to, &Held::at(space, returned.clone()));
        }
        let held: Held<'db> = self.gathered(returns, returned, &results)?;
        match returns {
            Pass::Address(_) => Ok(()),
            _ => self.store(to, &held),
        }
    }

    /// Apple's C has all that is behind `...` on the stack, in 8 bytes each,
    /// though registers are free. `before`: the signature up to there.
    ///
    /// Cranelift knows no such call. So this one fills the registers for
    /// numbers up, which nobody reads, and has the rest as numbers.
    fn put_on_stack(&mut self, before: IrSignature, values: &mut Vec<Value>) -> Done<IrSignature> {
        const REGISTERS: usize = 8;
        let mut signature: IrSignature = before;
        let behind: Vec<Value> = values.split_off(signature.params.len());
        // What comes back through memory has a register of its own.
        let used: usize = signature.params.iter().filter(|param| param.purpose == ArgumentPurpose::Normal && param.value_type.is_int()).map(|param| param.value_type.bytes().div_ceil(8) as usize).sum();
        let zero: Value = self.int(types::I64, 0);
        values.extend(std::iter::repeat_n(zero, REGISTERS.saturating_sub(used)));
        for value in behind {
            values.push(match self.type_of(value) {
                types::I64 => value,
                types::F64 => self.as_type(value, types::I64),
                ty if ty.is_int() && ty.bits() < 64 => self.bcx.ins().uextend(types::I64, value),
                ty => return Err(self.refuse(format!("a value of the kind `{ty}` in a call of a C function with `...`"))),
            });
        }
        signature.params.resize(values.len(), AbiParam::new(types::I64));
        Ok(signature)
    }

    /// C on Windows looks for a float behind `...` where a number would be.
    /// `count`: how many parameters come before that.
    fn put_in_registers_for_numbers(&mut self, count: usize, mut signature: IrSignature, values: &mut [Value]) -> IrSignature {
        for (param, value) in signature.params.iter_mut().zip(values).skip(count) {
            if param.value_type == types::F64 {
                *param = AbiParam::new(types::I64);
                *value = self.as_type(*value, types::I64);
            }
        }
        signature
    }

    /// C on Linux has to be told in a register of its own that there are floats.
    /// Cranelift knows no such call. So this one calls a function of the player's
    /// that does it, and hands on `code`'s address in the last register for
    /// floats.
    fn count_floats(&mut self, code: Code, mut signature: IrSignature, values: &mut Vec<Value>) -> Done<(Code, IrSignature)> {
        const REGISTERS: usize = 8;
        let used: usize = signature.params.iter().filter(|param| !param.value_type.is_int()).count();
        let free: usize = REGISTERS.checked_sub(used + 1).ok_or_else(|| self.refuse("more than 7 floats in a call of a C function with `...`"))?;
        let address: Value = match code {
            Code::Named(name) => self.address_of_name(name),
            Code::At(address) => address,
        };
        let zero: Value = self.bcx.ins().f64const(0.0);
        values.extend(std::iter::repeat_n(zero, free));
        values.push(self.as_type(address, types::F64));
        signature.params.extend(std::iter::repeat_n(AbiParam::new(types::F64), free + 1));
        Ok((Code::Named(message::Target::Foreign("rinko_call_with_floats".into())), signature))
    }

    fn emit_call(&mut self, code: Code, signature: &IrSignature, values: &[Value]) -> Done<Vec<Value>> {
        self.put_cleanups_together()?;
        let call: ir::Inst = match code {
            Code::Named(name) => {
                let function: FuncRef = self.function(name, signature);
                self.bcx.ins().call(function, values)
            }
            Code::At(address) => {
                let signature: SigRef = self.bcx.import_signature(signature.clone());
                self.bcx.ins().call_indirect(signature, address, values)
            }
        };
        self.may_panic(call);
        Ok(self.bcx.inst_results(call).to_vec())
    }

    fn push_argument(&mut self, arg: &Argument<'db>, of: &TypeLayout<'db>, pass: &Pass, values: &mut Vec<Value>) -> Done<()> {
        let held: &Held<'db> = &arg.held;
        match pass {
            Pass::Nothing => {}
            Pass::One(_) => {
                let held: Held<'db> = self.fitted(held, of)?;
                values.push(self.one(&held)?);
            }
            Pass::Two(..) => {
                let held: Held<'db> = self.fitted(held, of)?;
                let (first, second): (Value, Value) = self.two(&held)?;
                values.extend([first, second]);
            }
            Pass::Pieces(pieces) => {
                let start: Pointer = self.in_memory_of(held, pass_bytes(pass))?;
                for (at, param) in pieces {
                    let from: Pointer = start.plus(self, u64::from(*at));
                    values.push(from.load(self, param.value_type));
                }
            }
            Pass::Address(_) | Pass::Stack(_) => {
                let at: Pointer = match (held.form, arg.is_moved) {
                    (Form::At(at), true) => at,
                    _ => {
                        let own: Pointer = self.stack_space(held.of.size_bytes(), held.of.align_bytes())?;
                        self.write(own, held)?;
                        own
                    }
                };
                values.push(at.address(self));
            }
            Pass::WideAddress(_) => {
                let Form::AtWide(at, extra) = held.form else { return Err(self.refuse_type("an argument without a fixed size", of)) };
                values.extend([at.address(self), extra]);
            }
        }
        Ok(())
    }

    /// The argument as the parameter's own type, which may name lifetimes or a
    /// `dyn` in another way.
    fn fitted(&mut self, held: &Held<'db>, of: &TypeLayout<'db>) -> Done<Held<'db>> {
        match held.form {
            Form::One(_) | Form::Two(..) => Ok(held.clone()),
            _ if held.of.size_bytes() == of.size_bytes() => self.as_layout(held, of.clone()),
            _ => Err(self.refuse_type("an argument for a parameter of", of)),
        }
    }

    /// The value's address, with room to read `bytes` from there: a value of 3
    /// bytes goes into a register of 4.
    fn in_memory_of(&mut self, held: &Held<'db>, bytes: u64) -> Done<Pointer> {
        if held.of.size_bytes() >= bytes {
            return self.in_memory(held);
        }
        let space: Pointer = self.stack_space(bytes.next_multiple_of(8), held.of.align_bytes().max(8))?;
        self.write(space, held)?;
        Ok(space)
    }

    /// A value a function gave back, or got, in registers.
    fn gathered(&mut self, pass: &Pass, of: &TypeLayout<'db>, values: &[Value]) -> Done<Held<'db>> {
        Ok(match (pass, values) {
            (Pass::One(_), [value]) => Held::one(*value, of.clone()),
            (Pass::Two(..), [first, second]) => Held::two(*first, *second, of.clone()),
            (Pass::Pieces(pieces), _) => {
                let bytes: u64 = pass_bytes(pass).max(of.size_bytes());
                let space: Pointer = self.stack_space(bytes.next_multiple_of(8), of.align_bytes().max(8))?;
                for ((at, _), value) in pieces.iter().zip(values) {
                    let to: Pointer = space.plus(self, u64::from(*at));
                    to.store(self, *value);
                }
                self.in_registers(Held::at(space, of.clone()))
            }
            _ => Held { form: Form::Nothing, of: of.clone() },
        })
    }

    /// Calls a function of `core` that machine code needs by itself.
    pub fn call_known(&mut self, function: FunctionId, types: GenericArgs<'db>, args: &[Held<'db>]) -> Done<()> {
        let resolved: Resolved<'db> = self.world.resolve(function, types)?;
        let unit: TypeLayout<'db> = self.world.layout(self.world.interner().default_types().types.unit)?;
        let nowhere: Spot<'db> = Spot::at(Pointer::nowhere(1), unit);
        let args: Vec<Argument<'db>> = args.iter().map(|held| Argument { held: held.clone(), is_moved: true }).collect();
        self.call_resolved(&resolved, args, &nowhere)?;
        Ok(())
    }

    /// What drops the value at this address. `extra`: its length or table.
    pub fn call_drop(&mut self, instance: Instance<'db>, at: Pointer, extra: Option<Value>) -> Done<()> {
        self.links.need(instance);
        let address: Value = at.address(self);
        let values: Vec<Value> = std::iter::once(address).chain(extra).collect();
        let mut signature = IrSignature::new(self.target.call_conv());
        signature.params.extend(values.iter().map(|_| AbiParam::new(self.target.pointer)));
        self.emit_call(Code::Named(message::Target::Function(self.world.name(&instance))), &signature, &values)?;
        Ok(())
    }

    /// Calls the first function of a table, when it has one.
    pub fn call_drop_of_table(&mut self, at: Pointer, table: Value) -> Done<()> {
        let function: Value = self.table_entry(table, 0);
        let call: ir::Block = self.new_block();
        let next: ir::Block = self.new_block();
        self.bcx.ins().brif(function, call, &[], next, &[]);
        self.bcx.seal_block(call);
        self.bcx.switch_to_block(call);
        let address: Value = at.address(self);
        let mut signature = IrSignature::new(self.target.call_conv());
        signature.params.push(AbiParam::new(self.target.pointer));
        self.emit_call(Code::At(function), &signature, &[address])?;
        self.bcx.ins().jump(next, &[]);
        self.bcx.seal_block(next);
        self.bcx.switch_to_block(next);
        Ok(())
    }

    pub fn table_entry(&mut self, table: Value, index: usize) -> Value {
        let ty: ir::Type = self.pointer();
        let flags = MemFlagsData::trusted();
        self.bcx.ins().load(ty, flags, table, (index as u32 * ty.bytes()) as i32)
    }

    // ---- the function's own side

    /// Takes the parameters in the entry block: gives `passing.params` as
    /// values, and where to write what the function returns when that is in
    /// memory.
    pub fn take_params(&mut self, passing: &Passing<'db>, entry: ir::Block) -> Done<(Vec<Held<'db>>, Option<Pointer>)> {
        let all: Vec<Value> = self.bcx.block_params(entry).to_vec();
        let mut values = all.into_iter();
        let mut next = |make: &Self| values.next().ok_or_else(|| make.refuse("a function with fewer parameters than its type says"));
        let returns: Option<Pointer> = match passing.returns.1 {
            Pass::Address(_) => Some(Pointer::new(next(self)?)),
            _ => None,
        };
        let mut found: Vec<Held<'db>> = Vec::with_capacity(passing.params.len());
        for (of, pass) in &passing.params {
            found.push(match pass {
                Pass::Address(_) | Pass::Stack(_) => Held::at(Pointer::new(next(self)?), of.clone()),
                Pass::WideAddress(_) => Held { form: Form::AtWide(Pointer::new(next(self)?), next(self)?), of: of.clone() },
                Pass::Nothing => Held { form: Form::Nothing, of: of.clone() },
                Pass::One(_) => Held::one(next(self)?, of.clone()),
                Pass::Two(..) => Held::two(next(self)?, next(self)?, of.clone()),
                Pass::Pieces(pieces) => {
                    let values: Vec<Value> = pieces.iter().map(|_| next(self)).collect::<Done<_>>()?;
                    self.gathered(pass, of, &values)?
                }
            });
        }
        if passing.takes_location {
            self.caller = Some(next(self)?);
        }
        Ok((found, returns))
    }

    pub fn return_now(&mut self, returned: &Spot<'db>, pass: &Pass) -> Done<()> {
        let mut values: Vec<Value> = Vec::new();
        match pass {
            Pass::Nothing | Pass::Address(_) | Pass::WideAddress(_) | Pass::Stack(_) => {}
            _ => {
                let held: Held<'db> = self.read(returned);
                self.push_argument(&Argument { held, is_moved: true }, &returned.of.clone(), pass, &mut values)?;
            }
        }
        self.bcx.ins().return_(&values);
        Ok(())
    }
}

/// How many bytes the registers of `Pass::Pieces` take.
fn pass_bytes(pass: &Pass) -> u64 {
    let Pass::Pieces(pieces) = pass else { return 0 };
    pieces.iter().map(|(at, param)| u64::from(*at) + u64::from(param.value_type.bytes())).max().unwrap_or(0)
}

/// Whether an argument may be read from the place a call writes to.
fn is_in_same_memory(held: &Held<'_>, at: Pointer) -> bool {
    match held.form {
        Form::At(from) => from.has_same_base(&at),
        _ => false,
    }
}
