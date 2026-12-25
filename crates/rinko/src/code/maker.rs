//! What every part of making one function's code works with.

use cranelift_codegen::ir::{self, AbiParam, ExtFuncData, ExternalName, FuncRef, GlobalValue, GlobalValueData, InstBuilder, Signature, StackSlot, Type, UserExternalNameRef, Value, types};
use cranelift_frontend::{FunctionBuilder, Variable};
use hir_def::ItemContainerId;
use hir_ty::next_solver::Ty;
use rinko_player::message::{self, Data};
use rinko_player::name::{Name, NameSet};
use rustc_hash::FxHashMap;

use super::cleanup::Cleanups;
use super::lines::Lines;
use super::spot::Spot;
use super::target::Target;
use super::{Bodies, Boxed, Foreign, Need};
use crate::refusal::Refusal;
use crate::shorten::Checks;
use crate::steps::{Span, Steps};
use crate::world::{Instance, TypeLayout, World};

pub(crate) type Done<T> = Result<T, Refusal>;

pub(crate) struct Maker<'a, 'db> {
    pub world: &'a World<'db>,
    pub target: &'a Target,
    pub bodies: &'a dyn Bodies<'db>,
    pub instance: Instance<'db>,
    /// With every type in them known (`shorten`).
    pub steps: &'a Steps<'db>,
    /// The blocks from this one on hardly ever run.
    pub first_rare: usize,
    pub bcx: FunctionBuilder<'a>,
    /// By `LocalId`.
    pub locals: Vec<Spot<'db>>,
    /// By `FlagId`.
    pub flags: Vec<Flag>,
    /// Of numbers of 8 and 16 bits read from memory: the same with 64 bits.
    pub wide: FxHashMap<Value, Value>,
    /// By `BlockId`.
    pub blocks: Vec<ir::Block>,
    /// Whether the code made now hardly ever runs.
    pub is_rare: bool,
    /// By `BlockId`: whether the code so far jumps there.
    pub is_reached: Vec<bool>,
    /// In a `#[track_caller]` function: where it was called.
    pub caller: Option<Value>,
    /// The address of `rinko_stop`, in a function with a loop to stop.
    pub stop_byte: Option<Value>,
    pub checks: Checks,
    /// Of the step whose code is made now.
    pub span: Span,
    pub lines: Lines,
    pub links: Links<'db>,
    pub cleanups: Cleanups<'db>,
    /// The data of the constants this function has used.
    pub constant_names: FxHashMap<Instance<'db>, Name>,
}

/// Where a drop flag is.
#[derive(Clone, Copy)]
pub(crate) enum Flag {
    InRegister(Variable),
    /// Where a panic can read it.
    InMemory(StackSlot),
}

/// What the function's code refers to by name.
#[derive(Default)]
pub(crate) struct Links<'db> {
    pub data: Vec<Data>,
    data_names: NameSet,
    pub needs: Vec<Need<'db>>,
    pub foreign: Vec<Foreign>,
    pub boxed: Vec<Boxed<'db>>,
    /// With the number of places that name it.
    needed: FxHashMap<Instance<'db>, u32>,
    functions: FxHashMap<UserExternalNameRef, FuncRef>,
    addresses: FxHashMap<UserExternalNameRef, GlobalValue>,
}

impl<'db> Links<'db> {
    pub fn need(&mut self, instance: Instance<'db>) {
        let places: &mut u32 = self.needed.entry(instance).or_default();
        *places += 1;
        if *places == 1 {
            self.needs.push(Need::Code(instance));
        }
    }

    /// Whether the code names it at one place alone.
    pub fn is_named_once(&self, instance: &Instance<'db>) -> bool {
        self.needed.get(instance) == Some(&1)
    }

    /// Notes something of a C library that `declared` is in, if that is an
    /// `extern` block.
    pub fn need_foreign(&mut self, name: Name, declared: ItemContainerId) {
        if let ItemContainerId::ExternBlockId(block) = declared
            && !self.foreign.iter().any(|known| known.name == name)
        {
            self.foreign.push(Foreign { name, block });
        }
    }

    /// Whether the data is not there yet. Data of one name is the same.
    pub fn is_new_data(&mut self, name: Name) -> bool {
        self.data_names.insert(name)
    }
}

impl<'db> Maker<'_, 'db> {
    pub fn refuse(&self, what: impl Into<String>) -> Refusal {
        Refusal::new(what, self.span)
    }

    pub fn refuse_type(&self, what: &str, of: &TypeLayout<'db>) -> Refusal {
        self.refuse(format!("{what}: `{}`", self.world.type_name(of.ty)))
    }

    pub fn layout(&self, ty: Ty<'db>) -> Done<TypeLayout<'db>> {
        self.world.layout(ty).map_err(|why| self.at_span(why))
    }

    /// The function that the step whose code is made now was written in.
    pub fn scope(&self) -> &Instance<'db> {
        match self.span.scope.0 {
            0 => &self.instance,
            number => &self.steps.scopes[number as usize - 1].instance,
        }
    }

    /// The refusal with the place in the source it is about.
    pub fn at_span(&self, why: Refusal) -> Refusal {
        match why.span == Span::default() {
            true => Refusal::new(why.what, self.span),
            false => why,
        }
    }

    pub fn pointer(&self) -> Type {
        self.target.pointer
    }

    pub fn usize(&mut self, value: u64) -> Value {
        let ty: Type = self.pointer();
        self.bcx.ins().iconst(ty, value as i64)
    }

    pub fn bool(&mut self, value: bool) -> Value {
        self.bcx.ins().iconst(types::I8, i64::from(value))
    }

    /// A number of any size from its bits.
    pub fn int(&mut self, ty: Type, bits: u128) -> Value {
        if ty == types::I128 {
            let low: Value = self.bcx.ins().iconst(types::I64, bits as u64 as i64);
            let high: Value = self.bcx.ins().iconst(types::I64, (bits >> 64) as u64 as i64);
            return self.bcx.ins().iconcat(low, high);
        }
        let shift: u32 = 64 - ty.bits();
        self.bcx.ins().iconst(ty, ((bits as u64) << shift >> shift) as i64)
    }

    pub fn type_of(&self, value: Value) -> Type {
        self.bcx.func.dfg.value_type(value)
    }

    fn external(&mut self, to: message::Target) -> UserExternalNameRef {
        let number = self.target.names.number(to);
        self.bcx.func.declare_imported_user_function(number)
    }

    /// The address of a function or a piece of data.
    pub fn address_of_name(&mut self, to: message::Target) -> Value {
        let name: UserExternalNameRef = self.external(to);
        let value: GlobalValue = match self.links.addresses.get(&name) {
            Some(known) => *known,
            None => {
                let value = self.bcx.create_global_value(GlobalValueData::Symbol { name: ExternalName::user(name), offset: 0.into(), colocated: false, tls: false });
                self.links.addresses.insert(name, value);
                value
            }
        };
        let ty: Type = self.pointer();
        self.bcx.ins().symbol_value(ty, value)
    }

    /// A function to call by name. A live one is near enough for a short call:
    /// the player sees to it.
    pub fn function(&mut self, to: message::Target, signature: &Signature) -> FuncRef {
        let is_live: bool = matches!(to, message::Target::Function(_));
        let name: UserExternalNameRef = self.external(to);
        if let Some(known) = self.links.functions.get(&name)
            && self.bcx.func.dfg.signatures[self.bcx.func.dfg.ext_funcs[*known].signature] == *signature
        {
            return *known;
        }
        let signature = self.bcx.import_signature(signature.clone());
        let found: FuncRef = self.bcx.import_function(ExtFuncData { name: ExternalName::user(name), signature, colocated: is_live, patchable: false });
        self.links.functions.insert(name, found);
        found
    }

    /// Calls a function of the player's or of C's library.
    pub fn call_foreign(&mut self, name: &str, returns: &[Type], args: &[Value]) -> Vec<Value> {
        let mut signature = Signature::new(self.target.call_conv());
        signature.params.extend(args.iter().map(|arg| AbiParam::new(self.bcx.func.dfg.value_type(*arg))));
        signature.returns.extend(returns.iter().map(|ty| AbiParam::new(*ty)));
        let function: FuncRef = self.function(message::Target::Foreign(name.into()), &signature);
        let call = self.bcx.ins().call(function, args);
        if name.starts_with("rinko_") {
            self.may_panic(call);
        }
        self.bcx.inst_results(call).to_vec()
    }

    pub fn call_memcpy(&mut self, to: Value, from: Value, count: Value) {
        let pointer: Type = self.pointer();
        self.call_foreign("memcpy", &[pointer], &[to, from, count]);
    }

    /// Ends the block: nothing comes after.
    pub fn trap(&mut self) {
        self.bcx.ins().trap(ir::TrapCode::unwrap_user(1));
    }

    /// A block for more of the code that is made now.
    pub fn new_block(&mut self) -> ir::Block {
        let block: ir::Block = self.bcx.create_block();
        if self.is_rare {
            self.bcx.set_cold_block(block);
        }
        block
    }

    /// Goes on in a new block when `condition` is false, and runs `then` in a
    /// block of its own when it is true. That one is rare and must end itself.
    pub fn when_rare(&mut self, condition: Value, then: impl FnOnce(&mut Self) -> Done<()>) -> Done<()> {
        let rare: ir::Block = self.bcx.create_block();
        let next: ir::Block = self.new_block();
        self.bcx.ins().brif(condition, rare, &[], next, &[]);
        self.bcx.set_cold_block(rare);
        self.bcx.seal_block(rare);
        self.bcx.seal_block(next);
        self.bcx.switch_to_block(rare);
        then(self)?;
        self.bcx.switch_to_block(next);
        Ok(())
    }
}
