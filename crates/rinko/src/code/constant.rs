//! Constants, texts and statics: numbers in the code itself, everything else
//! as data the code reads.

use cranelift_codegen::ir::immediates::{Ieee32, Ieee64};
use cranelift_codegen::ir::{AbiParam, InstBuilder, Signature, Type, Value, types};
use hir_def::{Lookup, StaticId};
use hir_ty::next_solver::{ConstKind, GenericArgs, Ty, TyKind};
use rinko_player::message::{self, Data, DataKind, Link, LinkKind};
use rinko_player::name::Name;
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::{IntoKind, Ty as _};

use super::held::{Form, Held};
use super::maker::{Done, Maker};
use super::plain::{self, Plain};
use super::pointer::Pointer;
use super::shape::Shape;
use crate::steps::{Constant, NamedConst, Operand};
use crate::world::{Instance, ResolvedStatic, TypeLayout, What, World};
use crate::written::number_of;

impl<'db> Maker<'_, 'db> {
    pub fn operand(&mut self, operand: &Operand<'db>) -> Done<Held<'db>> {
        match operand {
            Operand::Copy(place) | Operand::Move(place) => {
                let spot = self.spot(place)?;
                Ok(self.read(&spot))
            }
            Operand::Constant(constant) => self.constant(constant),
        }
    }

    fn constant(&mut self, constant: &Constant<'db>) -> Done<Held<'db>> {
        match constant {
            Constant::Bits { bits, ty } => {
                let of: TypeLayout<'db> = self.layout(*ty)?;
                self.number(*bits, of)
            }
            Constant::Str(text) => self.text(text),
            Constant::Bytes(bytes) => {
                let interner = self.world.interner();
                let array: Ty<'db> = Ty::new_array(interner, interner.default_types().types.u8, bytes.len() as u64);
                let of: TypeLayout<'db> = self.world.layout(self.reference_to(array))?;
                let (address, _): (Value, Value) = self.bytes_address(bytes);
                Ok(Held::one(address, of))
            }
            Constant::CStr(bytes) => {
                let of = self.world.lang_items().CStr.ok_or_else(|| self.refuse("a C string without `core`"))?;
                let ty: Ty<'db> = Ty::new_adt(self.world.interner(), of.into(), GenericArgs::empty());
                let of: TypeLayout<'db> = self.world.layout(self.reference_to(ty))?;
                let (address, length): (Value, Value) = self.bytes_address(bytes);
                Ok(Held::two(address, length, of))
            }
            Constant::NoBytes(ty) => {
                let of: TypeLayout<'db> = self.layout(*ty)?;
                Ok(Held { form: Form::Nothing, of })
            }
            Constant::Named(named) => self.named(named),
            Constant::Param { value, ty } => {
                let of: TypeLayout<'db> = self.layout(*ty)?;
                let ConstKind::Value(value) = value.kind() else { return Err(self.refuse(format!("a constant it can't work out: {value:?}"))) };
                let Some(number) = value.value.inner().try_to_leaf() else { return Err(self.refuse_type("a constant parameter of", &of)) };
                self.number(number.to_bits_unchecked(), of)
            }
            Constant::Static { id, ty } => {
                let of: TypeLayout<'db> = self.layout(*ty)?;
                let address: Value = self.static_address(*id)?;
                Ok(Held::one(address, of))
            }
            Constant::Promoted { .. } => Err(self.refuse("a borrowed constant that no function has")),
            Constant::PromotedOf { instance, ty } => {
                let of: TypeLayout<'db> = self.layout(*ty)?;
                let to: Ty<'db> = of.ty.builtin_deref(true).ok_or_else(|| self.refuse_type("a borrowed constant as", &of))?;
                // Behind a `&mut` a constant's own code writes its value.
                let is_only_read: bool = matches!(of.ty.kind(), TyKind::Ref(_, _, Mutability::Not));
                let address: Value = self.constant_address(**instance, to, is_only_read)?;
                Ok(Held::one(address, of))
            }
        }
    }

    pub fn reference_to(&self, ty: Ty<'db>) -> Ty<'db> {
        let interner = self.world.interner();
        Ty::new_ref(interner, hir_ty::next_solver::Region::new_erased(interner), ty, Mutability::Not)
    }

    /// A number, a `bool`, a `char` or an address from its bits. A type made
    /// of one alone has the same bits.
    pub fn number(&mut self, bits: u128, of: TypeLayout<'db>) -> Done<Held<'db>> {
        match self.shape(&of) {
            Shape::One(ty) => Ok(Held::one(self.scalar(ty, bits), of)),
            Shape::Nothing => Ok(Held { form: Form::Nothing, of }),
            _ => Err(self.refuse_type("a number as", &of)),
        }
    }

    fn scalar(&mut self, ty: Type, bits: u128) -> Value {
        match ty {
            types::F32 => self.bcx.ins().f32const(Ieee32::with_bits(bits as u32)),
            types::F64 => self.bcx.ins().f64const(Ieee64::with_bits(bits as u64)),
            types::F16 => {
                let bits: Value = self.int(types::I16, bits);
                self.as_type(bits, ty)
            }
            types::F128 => {
                let bits: Value = self.int(types::I128, bits);
                self.as_type(bits, ty)
            }
            _ => self.int(ty, bits),
        }
    }

    pub fn text(&mut self, text: &str) -> Done<Held<'db>> {
        let ty: Ty<'db> = self.reference_to(self.world.interner().default_types().types.str);
        let of: TypeLayout<'db> = self.world.layout(ty)?;
        let (address, length): (Value, Value) = self.bytes_address(text.as_bytes());
        Ok(Held::two(address, length, of))
    }

    pub fn bytes_address(&mut self, bytes: &[u8]) -> (Value, Value) {
        let name: Name = self.bytes_data(bytes);
        let address: Value = self.address_of_name(message::Target::Data(name));
        (address, self.usize(bytes.len() as u64))
    }

    /// The name of data with these bytes.
    pub fn bytes_data(&mut self, bytes: &[u8]) -> Name {
        let name: Name = bytes_name(bytes);
        if self.links.is_new_data(name) {
            self.links.data.push(bytes_as_data(name, bytes));
        }
        name
    }

    fn named(&mut self, named: &NamedConst<'db>) -> Done<Held<'db>> {
        let of: TypeLayout<'db> = self.layout(named.ty)?;
        if self.shape(&of) == Shape::Nothing {
            return Ok(Held { form: Form::Nothing, of });
        }
        let instance: Instance<'db> = Instance::new(What::Const(named.id), named.args);
        // A plain number is in the code itself. This is what makes a loop with
        // `FALL_PER_SEC` in it fast.
        if let (Shape::One(ty), Some(plain)) = (self.shape(&of), plain::of_constant(self.world, self.bodies, &instance))
            && plain.links.is_empty()
            && ty.is_int() | (ty == types::F32) | (ty == types::F64)
        {
            let mut bits: [u8; 16] = [0; 16];
            bits[..plain.bytes.len().min(16)].copy_from_slice(&plain.bytes[..plain.bytes.len().min(16)]);
            return Ok(Held::one(self.scalar(ty, u128::from_le_bytes(bits)), of));
        }
        let address: Value = self.constant_address(instance, of.ty, true)?;
        Ok(self.in_registers(Held::at(Pointer::new(address), of)))
    }

    /// Where the constant's value is.
    fn constant_address(&mut self, instance: Instance<'db>, ty: Ty<'db>, is_only_read: bool) -> Done<Value> {
        let of: TypeLayout<'db> = self.world.layout(ty)?;
        if of.has_no_bytes() {
            return Ok(self.usize(of.align_bytes()));
        }
        let name: Name = match self.constant_names.get(&instance) {
            Some(known) => *known,
            None => {
                let name: Name = self.constant_data(instance, &of, is_only_read);
                self.constant_names.insert(instance, name);
                name
            }
        };
        Ok(self.address_of_name(message::Target::Data(name)))
    }

    /// Brings the constant's data along, and answers its name.
    fn constant_data(&mut self, instance: Instance<'db>, of: &TypeLayout<'db>, is_only_read: bool) -> Name {
        let align: u32 = of.align_bytes() as u32;
        let data: Data = match plain::of_constant(self.world, self.bodies, &instance) {
            Some(plain) => {
                let (own, others): (Data, Vec<Data>) = plain_as_data(self.world, &instance, plain, align, is_only_read);
                for one in others {
                    if self.links.is_new_data(one.name) {
                        self.links.data.push(one);
                    }
                }
                own
            }
            None => {
                self.links.need(instance);
                let name: Name = self.world.name(&instance);
                Data { name, kind: DataKind::Constant, bytes: vec![0; of.size_bytes() as usize].into(), align, links: Vec::new(), init: Some(name) }
            }
        };
        let name: Name = data.name;
        if self.links.is_new_data(name) {
            self.links.data.push(data);
        }
        name
    }

    /// Calls a compiled `fn() -> *mut T`.
    fn call_for_address(&mut self, symbol: String) -> Value {
        let mut signature = Signature::new(self.target.call_conv());
        signature.returns.push(AbiParam::new(self.target.pointer));
        let function = self.function(message::Target::Compiled(symbol.into()), &signature);
        let call = self.bcx.ins().call(function, &[]);
        self.bcx.inst_results(call)[0]
    }

    fn static_address(&mut self, id: StaticId) -> Done<Value> {
        let name: Name = match self.world.resolve_static(id).map_err(|why| self.at_span(why))? {
            ResolvedStatic::CompiledThreadLocal(symbol) => return Ok(self.call_for_address(symbol)),
            ResolvedStatic::Compiled(symbol) => return Ok(self.address_of_name(message::Target::Compiled(symbol.into()))),
            ResolvedStatic::Foreign(name) => {
                let name: Name = name.into();
                self.links.need_foreign(name, id.lookup(self.world.db).container);
                return Ok(self.address_of_name(message::Target::ForeignStatic(name)));
            }
            ResolvedStatic::Made(name) => name.into(),
        };
        let is_thread_local: bool = self.world.is_thread_local(id);
        if self.links.is_new_data(name) {
            let ty: Ty<'db> = self.world.db.type_for_static(id).instantiate_identity().skip_norm_wip();
            let of: TypeLayout<'db> = self.world.layout(self.world.fill(ty, GenericArgs::empty())?)?;
            self.links.need(Instance::whole(What::Static(id)));
            self.links.data.push(match is_thread_local {
                false => Data { name, kind: DataKind::Static, bytes: vec![0; of.size_bytes() as usize].into(), align: of.align_bytes() as u32, links: Vec::new(), init: Some(name) },
                true => {
                    let words: [u64; 3] = [of.size_bytes(), of.align_bytes(), 0];
                    let fill = Link { at: 16, kind: LinkKind::Absolute64, to: message::Target::Function(name), add: 0 };
                    Data { name, kind: DataKind::ThreadLocal, bytes: words.map(u64::to_le_bytes).concat().into(), align: 8, links: vec![fill], init: None }
                }
            });
        }
        let address: Value = self.address_of_name(message::Target::Data(name));
        let pointer: Type = self.pointer();
        Ok(match is_thread_local {
            true => self.call_foreign("rinko_thread_local", &[pointer], &[address])[0],
            false => address,
        })
    }
}

/// A constant's value as data, and what it has the addresses of.
///
/// Equal ones share an address, as rustc has it. `is_only_read`: nothing writes
/// to it.
pub(crate) fn plain_as_data<'db>(world: &World<'db>, instance: &Instance<'db>, plain: Plain, align: u32, is_only_read: bool) -> (Data, Vec<Data>) {
    let Plain { bytes, links, data } = plain;
    let name: Name = match is_only_read && links.is_empty() {
        true => format!("{} at {align}", bytes_name(&bytes)).into(),
        false => world.name(instance),
    };
    (Data { name, kind: DataKind::Constant, bytes: bytes.into(), align, links, init: None }, data)
}

/// The same bytes have the same name in every function.
pub(crate) fn bytes_name(bytes: &[u8]) -> Name {
    format!("bytes {:016x} {}", number_of(bytes), bytes.len()).into()
}

pub(crate) fn bytes_as_data(name: Name, bytes: &[u8]) -> Data {
    Data { name, kind: DataKind::Constant, bytes: bytes.to_vec().into(), align: 1, links: Vec::new(), init: None }
}
