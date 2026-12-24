//! What `#[derive(…)]` writes, and `Clone` of the types that have it from the
//! compiler.
//!
//! Follows `rustc_builtin_macros::deriving` (MIT or Apache-2.0).

use hir_def::builtin_derive::BuiltinDeriveImplMethod;
use hir_def::signatures::VariantFields;
use hir_def::{AdtId, BuiltinDeriveImplId, EnumVariantId, FunctionId, TraitId, VariantId};
use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::{IntoKind, Ty as _};

use super::writer::Writer;
use crate::refusal::Refusal;
use crate::steps::*;

type Done<T> = Result<T, Refusal>;

/// Up to here a derived `Debug` calls a function for just that many fields.
const FIELDS_WITH_OWN_FUNCTION: usize = 5;

impl<'db> Writer<'_, 'db> {
    fn method(&self, of: Option<TraitId>, name: &str) -> Done<FunctionId> {
        of.and_then(|of| self.world.method_of(of, name)).ok_or_else(|| Refusal::anywhere(format!("a derived `{name}` without `core`")))
    }

    fn lang_method(&self, name: &str) -> Done<FunctionId> {
        let lang = self.world.lang_items();
        self.method(
            match name {
                "clone" => lang.Clone,
                "default" => lang.Default,
                "fmt" => lang.Debug,
                "hash" => lang.Hash,
                "cmp" => lang.Ord,
                "partial_cmp" => lang.PartialOrd,
                _ => lang.PartialEq,
            },
            name,
        )
    }

    pub fn derived(&mut self, id: BuiltinDeriveImplId, method: BuiltinDeriveImplMethod, args: GenericArgs<'db>, params: &[Ty<'db>]) -> Done<()> {
        let of: AdtId = id.loc(self.world.db).adt;
        let count: usize = self.world.adt_arg_count(of).min(args.as_slice().len());
        let ty: Ty<'db> = Ty::new_adt(self.world.interner(), of, GenericArgs::new_from_slice(&args.as_slice()[..count]));
        match method {
            BuiltinDeriveImplMethod::clone => self.clone_of(ty),
            BuiltinDeriveImplMethod::default => self.default_of(ty),
            BuiltinDeriveImplMethod::fmt => self.debug_of(ty, params),
            BuiltinDeriveImplMethod::hash => self.hash_of(ty, params),
            BuiltinDeriveImplMethod::cmp => self.order_of(ty, "cmp"),
            BuiltinDeriveImplMethod::partial_cmp => self.order_of(ty, "partial_cmp"),
            BuiltinDeriveImplMethod::eq => self.equality_of(ty),
        }
    }

    /// The variants to go through: of a struct the one thing it is.
    fn each_shape(&mut self, ty: Ty<'db>, mut body: impl FnMut(&mut Self, Place<'db>, Option<EnumVariantId>) -> Done<()>) -> Done<()> {
        let this: Place<'db> = self.param(0).then(Part::Deref);
        match self.world.enum_variants(ty) {
            None => body(self, this, None),
            Some(_) => self.for_variant_of(&this.clone(), ty, |write, variant| body(write, this.then(Part::Variant(variant)), Some(variant))),
        }
    }

    /// A field of `*self` as a `&T`. One of a packed struct is copied first:
    /// it may lie at an address that a `&T` can't have.
    fn borrow_field(&mut self, of: &Place<'db>, field: u32, ty: Ty<'db>, is_packed: bool) -> Operand<'db> {
        let place: Place<'db> = of.then(Part::Field(field));
        if !is_packed {
            return self.borrow(place, ty);
        }
        let copy: Place<'db> = self.local(ty);
        self.set(copy.clone(), Value::Use(Operand::Copy(place)));
        self.borrow(copy, ty)
    }

    fn is_packed(&self, ty: Ty<'db>) -> bool {
        let TyKind::Adt(adt, _) = ty.kind() else { return false };
        hir_def::attrs::AttrFlags::repr(self.world.db, adt.def_id()).is_some_and(|repr| repr.packed())
    }

    fn whole(ty: Ty<'db>, variant: Option<EnumVariantId>) -> Aggregate<'db> {
        match (ty.kind(), variant) {
            (TyKind::Adt(..), Some(id)) => Aggregate::Adt { variant: id.into(), ty },
            (TyKind::Adt(adt, _), None) => match adt.def_id() {
                AdtId::StructId(id) => Aggregate::Adt { variant: id.into(), ty },
                AdtId::UnionId(id) => Aggregate::Adt { variant: id.into(), ty },
                AdtId::EnumId(_) => Aggregate::Tuple(ty),
            },
            (TyKind::Closure(..), _) => Aggregate::Closure(ty),
            _ => Aggregate::Tuple(ty),
        }
    }

    // ---- Clone and Default

    pub fn clone_of(&mut self, ty: Ty<'db>) -> Done<()> {
        let this: Place<'db> = self.param(0).then(Part::Deref);
        if self.world.is_copy(ty) {
            self.set(Place::of(RETURNED), Value::Use(Operand::Copy(this)));
            return Ok(());
        }
        let clone: FunctionId = self.lang_method("clone")?;
        if let TyKind::Array(item, count) = ty.kind() {
            let count: Operand<'db> = self.usize_const(count)?;
            return self.for_each(count, |write, index| {
                let from: Operand<'db> = write.borrow(this.then(Part::Index(index)), item);
                write.call_function(clone, &[item.into()], vec![from], Place::of(RETURNED).then(Part::Index(index)));
                Ok(())
            });
        }
        let is_packed: bool = self.is_packed(ty);
        self.each_shape(ty, |write, this, variant| {
            let mut fields: Vec<Operand<'db>> = Vec::new();
            for (index, field) in write.field_types(ty, variant)?.into_iter().enumerate() {
                let from: Operand<'db> = write.borrow_field(&this, index as u32, field, is_packed);
                let to: Place<'db> = write.local(field);
                write.call_function(clone, &[field.into()], vec![from], to.clone());
                write.at_panic = write.cleanup(to.clone(), field, write.at_panic);
                fields.push(Operand::Move(to));
            }
            write.at_panic = None;
            write.set(Place::of(RETURNED), Value::Aggregate { of: Self::whole(ty, variant), fields });
            Ok(())
        })
    }

    fn default_of(&mut self, ty: Ty<'db>) -> Done<()> {
        let default: FunctionId = self.lang_method("default")?;
        let variant: Option<EnumVariantId> = match ty.kind() {
            TyKind::Adt(adt, _) => match adt.def_id() {
                AdtId::EnumId(id) => Some(self.world.default_variant(id).ok_or_else(|| Refusal::anywhere(format!("the `Default` of `{}`: no variant has `#[default]`", self.world.type_name(ty))))?),
                _ => None,
            },
            _ => None,
        };
        let mut fields: Vec<Operand<'db>> = Vec::new();
        for field in self.field_types(ty, variant)? {
            let to: Place<'db> = self.local(field);
            self.call_function(default, &[field.into()], Vec::new(), to.clone());
            self.at_panic = self.cleanup(to.clone(), field, self.at_panic);
            fields.push(Operand::Move(to));
        }
        self.set(Place::of(RETURNED), Value::Aggregate { of: Self::whole(ty, variant), fields });
        Ok(())
    }

    // ---- Hash

    fn hash_of(&mut self, ty: Ty<'db>, params: &[Ty<'db>]) -> Done<()> {
        let hash: FunctionId = self.lang_method("hash")?;
        let state: Place<'db> = self.param(1);
        let hasher: Ty<'db> = params.get(1).and_then(|state| state.builtin_deref(true)).ok_or_else(|| Refusal::anywhere("a derived `hash` without a hasher"))?;
        let has_number: bool = self.world.enum_variants(ty).is_some_and(|variants| variants.len() > 1);
        if has_number {
            let number: Place<'db> = self.discriminant(&self.param(0).then(Part::Deref), ty);
            let number_ty: Ty<'db> = self.world.discriminant_type(ty);
            self.hash_one(hash, number, number_ty, &state, hasher);
        }
        let is_packed: bool = self.is_packed(ty);
        self.each_shape(ty, |write, this, variant| {
            for (index, field) in write.field_types(ty, variant)?.into_iter().enumerate() {
                let from: Operand<'db> = write.borrow_field(&this, index as u32, field, is_packed);
                let nowhere: Place<'db> = write.local(write.unit());
                let state: Operand<'db> = write.borrow_again(&state, hasher);
                write.call_function(hash, &[field.into(), hasher.into()], vec![from, state], nowhere);
            }
            Ok(())
        })
    }

    fn hash_one(&mut self, hash: FunctionId, place: Place<'db>, ty: Ty<'db>, state: &Place<'db>, hasher: Ty<'db>) {
        let from: Operand<'db> = self.borrow(place, ty);
        let nowhere: Place<'db> = self.local(self.unit());
        let state: Operand<'db> = self.borrow_again(state, hasher);
        self.call_function(hash, &[ty.into(), hasher.into()], vec![from, state], nowhere);
    }

    /// `&mut *state`.
    fn borrow_again(&mut self, state: &Place<'db>, ty: Ty<'db>) -> Operand<'db> {
        let reference: Ty<'db> = self.reference(ty, Mutability::Mut);
        let again: Place<'db> = self.local(reference);
        self.set(again.clone(), Value::Address(state.then(Part::Deref)));
        Operand::Move(again)
    }

    // ---- PartialEq, PartialOrd and Ord

    /// The two values the function compares.
    fn both(&self, variant: Option<EnumVariantId>) -> (Place<'db>, Place<'db>) {
        let within = |place: Place<'db>| match variant {
            Some(id) => place.then(Part::Variant(id)),
            None => place,
        };
        (within(self.param(0).then(Part::Deref)), within(self.param(1).then(Part::Deref)))
    }

    fn is_plain(ty: Ty<'db>) -> bool {
        matches!(ty.kind(), TyKind::Bool | TyKind::Char | TyKind::Int(_) | TyKind::Uint(_) | TyKind::Float(_))
    }

    fn equality_of(&mut self, ty: Ty<'db>) -> Done<()> {
        let equal: FunctionId = self.lang_method("eq")?;
        let result: Place<'db> = Place::of(RETURNED);
        let bool: Ty<'db> = self.bool();
        let is_packed: bool = self.is_packed(ty);
        let different: BlockId = self.new_block();
        let after: BlockId = self.new_block();
        let has_number: bool = self.world.enum_variants(ty).is_some_and(|variants| variants.len() > 1);
        if has_number {
            let (one, other): (Place<'db>, Place<'db>) = self.both(None);
            let (one, other): (Place<'db>, Place<'db>) = (self.discriminant(&one, ty), self.discriminant(&other, ty));
            let is_other: Place<'db> = self.local(bool);
            self.set(is_other.clone(), Value::Binary { op: BinaryOp::Ne, left: Operand::Copy(one), right: Operand::Copy(other) });
            self.when(is_other, different);
        }
        self.each_shape(ty, |write, _, variant| {
            let (one, other): (Place<'db>, Place<'db>) = write.both(variant);
            let fields: Vec<(usize, Ty<'db>)> = write.field_types(ty, variant)?.into_iter().enumerate().collect();
            // Numbers first: they are quick to compare.
            let (plain, others): (Vec<_>, Vec<_>) = fields.into_iter().partition(|(_, ty)| Self::is_plain(*ty));
            for (index, field) in plain.into_iter().chain(others) {
                let is_other: Place<'db> = write.local(bool);
                let index: u32 = index as u32;
                match Self::is_plain(field) {
                    true => write.set(is_other.clone(), Value::Binary { op: BinaryOp::Ne, left: Operand::Copy(one.then(Part::Field(index))), right: Operand::Copy(other.then(Part::Field(index))) }),
                    false => {
                        let is_same: Place<'db> = write.local(bool);
                        let args: Vec<Operand<'db>> = vec![write.borrow_field(&one, index, field, is_packed), write.borrow_field(&other, index, field, is_packed)];
                        write.call_function(equal, &[field.into(), field.into()], args, is_same.clone());
                        write.set(is_other.clone(), Value::Not(Operand::Copy(is_same)));
                    }
                }
                write.when(is_other, different);
            }
            Ok(())
        })?;
        self.set(result.clone(), Value::Use(self.number(1, bool)));
        self.end(End::Goto(after));
        self.go_on_in(different);
        self.set(result, Value::Use(self.number(0, bool)));
        self.end(End::Goto(after));
        self.go_on_in(after);
        Ok(())
    }

    /// `cmp` or `partial_cmp`: the first field that differs decides.
    fn order_of(&mut self, ty: Ty<'db>, name: &str) -> Done<()> {
        let compare: FunctionId = self.lang_method(name)?;
        let is_partial: bool = name == "partial_cmp";
        let result: Place<'db> = Place::of(RETURNED);
        let after: BlockId = self.new_block();
        let types = |ty: Ty<'db>| if is_partial { vec![ty.into(), ty.into()] } else { vec![ty.into()] };
        let has_number: bool = self.world.enum_variants(ty).is_some_and(|variants| variants.len() > 1);
        self.set_equal(&result, is_partial)?;
        if has_number {
            let (one, other): (Place<'db>, Place<'db>) = self.both(None);
            let number_ty: Ty<'db> = self.world.discriminant_type(ty);
            let (one, other): (Place<'db>, Place<'db>) = (self.discriminant(&one, ty), self.discriminant(&other, ty));
            let args: Vec<Operand<'db>> = vec![self.borrow(one, number_ty), self.borrow(other, number_ty)];
            self.call_function(compare, &types(number_ty), args, result.clone());
            self.when_not_equal(&result, is_partial, after)?;
        }
        let is_packed: bool = self.is_packed(ty);
        self.each_shape(ty, |write, _, variant| {
            let (one, other): (Place<'db>, Place<'db>) = write.both(variant);
            for (index, field) in write.field_types(ty, variant)?.into_iter().enumerate() {
                let args: Vec<Operand<'db>> = vec![write.borrow_field(&one, index as u32, field, is_packed), write.borrow_field(&other, index as u32, field, is_packed)];
                write.call_function(compare, &types(field), args, result.clone());
                write.when_not_equal(&result, is_partial, after)?;
            }
            Ok(())
        })?;
        self.end(End::Goto(after));
        self.go_on_in(after);
        Ok(())
    }

    fn ordering(&self) -> Done<(Ty<'db>, EnumVariantId)> {
        let none = || Refusal::anywhere("a derived comparison without `core`");
        let of = self.world.lang_items().Ordering.ok_or_else(none)?;
        let ty: Ty<'db> = Ty::new_adt(self.world.interner(), of.into(), GenericArgs::empty());
        // `Less`, `Equal`, `Greater`.
        Ok((ty, *self.world.enum_variants(ty).unwrap_or_default().get(1).ok_or_else(none)?))
    }

    /// `Equal` or `Some(Equal)`: what a type without fields gives.
    fn set_equal(&mut self, result: &Place<'db>, is_partial: bool) -> Done<()> {
        let (ordering, equal): (Ty<'db>, EnumVariantId) = self.ordering()?;
        let value: Value<'db> = Value::Aggregate { of: Aggregate::Adt { variant: equal.into(), ty: ordering }, fields: Vec::new() };
        if !is_partial {
            self.set(result.clone(), value);
            return Ok(());
        }
        let lang = self.world.lang_items();
        let (Some(option), Some(some)) = (lang.Option, lang.OptionSome) else { return Err(Refusal::anywhere("a derived comparison without `core`")) };
        let order: Place<'db> = self.local(ordering);
        self.set(order.clone(), value);
        let ty: Ty<'db> = Ty::new_adt(self.world.interner(), option.into(), GenericArgs::new_from_slice(&[ordering.into()]));
        self.set(result.clone(), Value::Aggregate { of: Aggregate::Adt { variant: some.into(), ty }, fields: vec![Operand::Copy(order)] });
        Ok(())
    }

    /// Goes to `then` unless the two were equal.
    fn when_not_equal(&mut self, result: &Place<'db>, is_partial: bool, then: BlockId) -> Done<()> {
        let (ordering, _): (Ty<'db>, EnumVariantId) = self.ordering()?;
        let mut order: Place<'db> = result.clone();
        if is_partial {
            let lang = self.world.lang_items();
            let (Some(option), Some(some)) = (lang.Option, lang.OptionSome) else { return Err(Refusal::anywhere("a derived comparison without `core`")) };
            let ty: Ty<'db> = Ty::new_adt(self.world.interner(), option.into(), GenericArgs::new_from_slice(&[ordering.into()]));
            let is_some: Place<'db> = self.discriminant(result, ty);
            let next: BlockId = self.new_block();
            self.end(End::Switch { value: Operand::Copy(is_some), targets: vec![(0, then)], otherwise: next });
            self.go_on_in(next);
            order = result.then(Part::Variant(some)).then(Part::Field(0));
        }
        let number: Place<'db> = self.discriminant(&order, ordering);
        let next: BlockId = self.new_block();
        // `Equal` is 0.
        self.end(End::Switch { value: Operand::Copy(number), targets: vec![(0, next)], otherwise: then });
        self.go_on_in(next);
        Ok(())
    }

    // ---- Debug

    fn debug_of(&mut self, ty: Ty<'db>, params: &[Ty<'db>]) -> Done<()> {
        let formatter: Ty<'db> = params.get(1).and_then(|it| it.builtin_deref(true)).ok_or_else(|| Refusal::anywhere("a derived `fmt` without a formatter"))?;
        let is_packed: bool = self.is_packed(ty);
        self.each_shape(ty, |write, this, variant| {
            let mut name: String = match (variant, ty.kind()) {
                (Some(id), _) => write.world.enum_variant_name(id),
                (None, TyKind::Adt(adt, _)) => write.world.adt_name(adt.def_id()).rsplit("::").next().unwrap_or_default().to_string(),
                _ => String::new(),
            };
            let fields: Vec<Ty<'db>> = write.field_types(ty, variant)?;
            let f: Operand<'db> = write.borrow_again(&write.param(1), formatter);
            if fields.is_empty() {
                let write_str: FunctionId = write.world.own_method(formatter, "write_str")?;
                write.call_function(write_str, &[], vec![f, Operand::Constant(Constant::Str(name.into()))], Place::of(RETURNED));
                return Ok(());
            }
            let mut names: Option<Vec<String>> = write.field_names(ty, variant);
            // Since Rust 1.101 all names are one text, `Point x y`, and a tuple
            // is a struct whose fields have none.
            if write.world.own_method(formatter, "debug_tuple_fields_finish").is_err() {
                names.replace(Vec::new()).into_iter().flatten().for_each(|field| name = format!("{name} {field}"));
            }
            let mut args: Vec<Operand<'db>> = vec![f, Operand::Constant(Constant::Str(name.into()))];
            let kind: &str = if names.is_some() { "struct" } else { "tuple" };
            let count: usize = fields.len();
            let has_own_function: bool = count <= FIELDS_WITH_OWN_FUNCTION;
            let function: String = match has_own_function {
                true => format!("debug_{kind}_field{count}_finish"),
                false => format!("debug_{kind}_fields_finish"),
            };
            let function: FunctionId = write.world.own_method(formatter, &function)?;
            let mut values: Vec<Operand<'db>> = Vec::with_capacity(count);
            let dyn_debug: Ty<'db> = write.dyn_debug(function, has_own_function)?;
            for (index, field) in fields.iter().enumerate() {
                let value: Operand<'db> = write.borrow_field(&this, index as u32, *field, is_packed);
                values.push(write.as_dyn(value, *field, index + 1 == count, dyn_debug));
            }
            let names: Vec<Operand<'db>> = names.unwrap_or_default().into_iter().map(|name| Operand::Constant(Constant::Str(name.into()))).collect();
            match has_own_function {
                true => {
                    let mut names = names.into_iter();
                    for value in values {
                        args.extend(names.next());
                        args.push(value);
                    }
                }
                false => {
                    if !names.is_empty() {
                        let text: Ty<'db> = write.reference(write.world.interner().default_types().types.str, Mutability::Not);
                        args.push(write.as_slice(names, text));
                    }
                    args.push(write.as_slice(values, dyn_debug));
                }
            }
            write.call_function(function, &[], args, Place::of(RETURNED));
            Ok(())
        })
    }

    /// The names of the fields, when they have some.
    fn field_names(&self, ty: Ty<'db>, variant: Option<EnumVariantId>) -> Option<Vec<String>> {
        let TyKind::Adt(adt, _) = ty.kind() else { return None };
        let of: VariantId = match (variant, adt.def_id()) {
            (Some(id), _) => id.into(),
            (None, AdtId::StructId(id)) => id.into(),
            _ => return None,
        };
        let fields: &VariantFields = of.fields(self.world.db);
        matches!(fields.shape, hir_def::item_tree::FieldsShape::Record).then(|| fields.fields().iter().map(|(_, field)| field.name.as_str().to_string()).collect())
    }

    /// `&dyn Debug`, as the function takes it.
    fn dyn_debug(&self, function: FunctionId, has_own_function: bool) -> Done<Ty<'db>> {
        let signature = self.world.signature(&crate::world::Instance::new(crate::world::What::Function(function), GenericArgs::empty()))?;
        let last: Option<Ty<'db>> = signature.params.last().copied();
        let found: Option<Ty<'db>> = match has_own_function {
            true => last,
            false => last.and_then(|slice| slice.builtin_deref(true)?.builtin_index()),
        };
        found.ok_or_else(|| Refusal::anywhere("a derived `fmt` with another `core`"))
    }

    /// `value` as `&dyn Debug`. The last field may be one without a fixed
    /// size: the address of its `&T` goes in.
    fn as_dyn(&mut self, value: Operand<'db>, ty: Ty<'db>, is_last: bool, dyn_debug: Ty<'db>) -> Operand<'db> {
        let mut value: Operand<'db> = value;
        if is_last && let Operand::Move(place) = value {
            let reference: Ty<'db> = self.reference(ty, Mutability::Not);
            value = self.borrow(place, reference);
        }
        let to: Place<'db> = self.local(dyn_debug);
        self.set(to.clone(), Value::Cast { how: Cast::Unsize, from: value, to: dyn_debug });
        Operand::Move(to)
    }

    /// `&[…]` of these values.
    fn as_slice(&mut self, values: Vec<Operand<'db>>, item: Ty<'db>) -> Operand<'db> {
        let interner = self.world.interner();
        let array: Ty<'db> = Ty::new_array(interner, item, values.len() as u64);
        let all: Place<'db> = self.local(array);
        self.set(all.clone(), Value::Aggregate { of: Aggregate::Array(array), fields: values });
        let borrowed: Operand<'db> = self.borrow(all, array);
        let slice: Ty<'db> = self.reference(Ty::new_slice(interner, item), Mutability::Not);
        let to: Place<'db> = self.local(slice);
        self.set(to.clone(), Value::Cast { how: Cast::Unsize, from: borrowed, to: slice });
        Operand::Move(to)
    }
}
