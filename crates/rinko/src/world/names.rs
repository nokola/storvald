//! What a function, a type or a constant is called, in one spelling: the one
//! `rustc-demangle` gives for rustc's own symbols.
//!
//! Needed twice: a compiled function is found by its name (`Compiled`), and a
//! live function keeps its name from one change to the next.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::hash::BuildHasher as _;
use std::rc::Rc;

use base_db::Crate;
use hir_def::expr_store::{Body, ExpressionStore};
use hir_def::hir::ExprId;
use hir_def::nameres::DefMap;
use hir_def::signatures::{ConstSignature, EnumSignature, FunctionSignature, StaticSignature, StructSignature, TraitSignature, TypeAliasSignature, UnionSignature};
use hir_def::{AdtId, AssocItemId, BlockIdLt, DefWithBodyId, EnumVariantId, ExpressionStoreOwnerId, FunctionId, GenericDefId, HasModule, ImplId, ItemContainerId, Lookup, ModuleDefId, ModuleIdLt, StaticId, TraitId};
use hir_ty::InferBodyId;
use hir_ty::next_solver::{Const, ConstKind, GenericArgs, TraitRef, Ty, TyKind};
use rustc_ast_ir::Mutability;
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::{GenericArgs as _, IntoKind, Safety as _};
use rustc_type_ir::{ExistentialPredicate, FloatTy, IntTy, UintTy};

use super::places::Places;
use super::{ClosureId, Instance, What, World};
use crate::steps::ConstBody;

#[derive(Default)]
pub(super) struct Names<'db> {
    of: RefCell<FxHashMap<Instance<'db>, String>>,
    modules: RefCell<FxHashMap<ModuleIdLt<'db>, String>>,
    /// Which function a block with items of its own is in.
    block_owners: RefCell<FxHashMap<BlockIdLt<'db>, DefWithBodyId>>,
    places: RefCell<FxHashMap<ExpressionStoreOwnerId, Rc<Places>>>,
}

impl<'db> World<'db> {
    /// The instance's name. The same in every change, and no two share one.
    pub fn name(&self, instance: &Instance<'db>) -> String {
        if let Some(known) = self.names.of.borrow().get(instance) {
            return known.clone();
        }
        let name: String = self.make_name(instance);
        self.names.of.borrow_mut().insert(*instance, name.clone());
        name
    }

    fn make_name(&self, instance: &Instance<'db>) -> String {
        let args: GenericArgs<'db> = instance.args;
        match instance.what {
            What::Function(id) => self.function_name(id, args),
            What::Closure(id) => self.closure_name(id, args),
            What::ClosureByValue(id) => format!("{} by value", self.closure_name(id, args)),
            What::CallThroughPointer(ty) => format!("call `{}`", self.type_name(ty)),
            What::CallThroughTable { id, .. } => format!("{} through its table", self.function_name(id, args)),
            What::WithoutLocation(id) => format!("{} without location", self.function_name(id, args)),
            What::SelfByAddress(id) => format!("{} of `self` by address", self.function_name(id, args)),
            What::Main(id) => format!("run {}", self.function_name(id, args)),
            What::Constructor(variant) => format!("make {}", self.variant_name(variant, args)),
            What::Drop(ty) => format!("drop `{}`", self.type_name(ty)),
            What::Clone(ty) => format!("clone `{}`", self.type_name(ty)),
            What::Derived { id, method } => {
                let of = id.loc(self.db);
                format!("derived <{} as {}>::{method:?}{}", self.adt_name(of.adt), of.trait_.name().as_str(), self.args_text(args.as_slice().iter().filter_map(|arg| arg.ty()), true))
            }
            What::Const(body) => format!("const {}", self.const_name(body, args)),
            What::Static(id) => self.static_name(id),
            What::Promoted { of, index } => format!("{} piece {index}", self.make_name(&Instance { what: of.into(), args })),
        }
    }

    /// `core::option::Option<u32>`, `&[u8]`.
    pub fn type_name(&self, ty: Ty<'db>) -> String {
        let mut out = String::new();
        self.write_type(&mut out, ty);
        out
    }

    fn write_type(&self, out: &mut String, ty: Ty<'db>) {
        let item = |out: &mut String, item: Ty<'db>| self.write_type(out, item);
        match ty.kind() {
            TyKind::Bool => out.push_str("bool"),
            TyKind::Char => out.push_str("char"),
            TyKind::Str => out.push_str("str"),
            TyKind::Never => out.push('!'),
            TyKind::Int(it) => out.push_str(match it {
                IntTy::Isize => "isize",
                IntTy::I8 => "i8",
                IntTy::I16 => "i16",
                IntTy::I32 => "i32",
                IntTy::I64 => "i64",
                IntTy::I128 => "i128",
            }),
            TyKind::Uint(it) => out.push_str(match it {
                UintTy::Usize => "usize",
                UintTy::U8 => "u8",
                UintTy::U16 => "u16",
                UintTy::U32 => "u32",
                UintTy::U64 => "u64",
                UintTy::U128 => "u128",
            }),
            TyKind::Float(it) => out.push_str(match it {
                FloatTy::F16 => "f16",
                FloatTy::F32 => "f32",
                FloatTy::F64 => "f64",
                FloatTy::F128 => "f128",
            }),
            TyKind::Adt(adt, args) => {
                out.push_str(&self.adt_name(adt.def_id()));
                self.write_args(out, args, false);
            }
            TyKind::Foreign(id) => {
                let id = id.0;
                let _ = write!(out, "{}::{}", self.module_name(id.module(self.db)), TypeAliasSignature::of(self.db, id).name.as_str());
            }
            TyKind::Array(of, count) => {
                out.push('[');
                item(out, of);
                out.push_str("; ");
                self.write_const(out, count);
                out.push(']');
            }
            TyKind::Slice(of) => {
                out.push('[');
                item(out, of);
                out.push(']');
            }
            TyKind::RawPtr(to, mutability) => {
                out.push_str(if mutability == Mutability::Mut { "*mut " } else { "*const " });
                item(out, to);
            }
            TyKind::Ref(_, to, mutability) => {
                out.push_str(if mutability == Mutability::Mut { "&mut " } else { "&" });
                item(out, to);
            }
            TyKind::Tuple(items) => {
                out.push('(');
                for (index, one) in items.as_slice().iter().enumerate() {
                    if index > 0 {
                        out.push_str(", ");
                    }
                    item(out, *one);
                }
                out.push_str(if items.as_slice().len() == 1 { ",)" } else { ")" });
            }
            TyKind::FnPtr(types, header) => {
                if !header.safety().is_safe() {
                    out.push_str("unsafe ");
                }
                let abi = header.abi();
                if abi != rustc_abi::ExternAbi::Rust {
                    let _ = write!(out, "extern {:?} ", abi.as_str());
                }
                out.push_str("fn(");
                let types = types.skip_binder();
                for (index, one) in types.inputs().iter().enumerate() {
                    if index > 0 {
                        out.push_str(", ");
                    }
                    item(out, *one);
                }
                out.push(')');
                if !types.output().is_unit() {
                    out.push_str(" -> ");
                    item(out, types.output());
                }
            }
            TyKind::FnDef(id, args) => {
                let instance = match id.0 {
                    hir_def::CallableDefId::FunctionId(id) => What::Function(id),
                    hir_def::CallableDefId::StructId(id) => What::Constructor(id.into()),
                    hir_def::CallableDefId::EnumVariantId(id) => What::Constructor(id.into()),
                };
                out.push_str(&self.name(&Instance { what: instance, args }));
            }
            TyKind::Closure(id, args) => out.push_str(&self.closure_name(id.0, args)),
            TyKind::Dynamic(bounds, _) => self.write_dyn(out, bounds),
            TyKind::Pat(of, range) => {
                item(out, of);
                let _ = write!(out, " is {range:?}");
            }
            // None of these is left once the type parameters are filled in.
            _ => {
                let _ = write!(out, "{ty:?}");
            }
        }
    }

    fn write_dyn(&self, out: &mut String, bounds: hir_ty::next_solver::BoundExistentialPredicates<'db>) {
        out.push_str("dyn ");
        let mut items: Vec<String> = Vec::new();
        let mut assoc: Vec<String> = Vec::new();
        for bound in bounds.as_slice() {
            match bound.skip_binder() {
                ExistentialPredicate::Trait(it) => {
                    let mut text: String = self.trait_name(it.def_id.0);
                    self.write_args(&mut text, it.args, false);
                    items.insert(0, text);
                }
                ExistentialPredicate::Projection(it) => {
                    let mut text = String::new();
                    let _ = write!(text, "{:?} = ", it.def_id);
                    if let hir_ty::next_solver::TermKind::Ty(ty) = it.term.kind() {
                        self.write_type(&mut text, ty);
                    }
                    assoc.push(text);
                }
                ExistentialPredicate::AutoTrait(id) => items.push(self.trait_name(id.0)),
            }
        }
        if !assoc.is_empty() && let Some(first) = items.first_mut() {
            match first.strip_suffix('>') {
                Some(open) => *first = format!("{open}, {}>", assoc.join(", ")),
                None => *first = format!("{first}<{}>", assoc.join(", ")),
            }
        }
        out.push_str(&items.join(" + "));
    }

    fn write_const(&self, out: &mut String, value: Const<'db>) {
        if let Ok(count) = self.usize_of(value) {
            let _ = write!(out, "{count}");
        } else if let ConstKind::Value(value) = value.kind() {
            let _ = write!(out, "{:?}", value.value);
        } else {
            let _ = write!(out, "{value:?}");
        }
    }

    /// `<A, B>`, or `::<A, B>` after a function's name. Lifetimes are left
    /// out, and so is the whole when nothing else is there.
    fn write_args(&self, out: &mut String, args: GenericArgs<'db>, is_after_function: bool) {
        let mut is_first = true;
        for arg in args.as_slice() {
            if arg.region().is_some() {
                continue;
            }
            out.push_str(match (is_first, is_after_function) {
                (true, true) => "::<",
                (true, false) => "<",
                (false, _) => ", ",
            });
            is_first = false;
            match (arg.ty(), arg.konst()) {
                (Some(ty), _) => self.write_type(out, ty),
                (_, Some(value)) => self.write_const(out, value),
                _ => {}
            }
        }
        if !is_first {
            out.push('>');
        }
    }

    fn args_text(&self, types: impl Iterator<Item = Ty<'db>>, is_after_function: bool) -> String {
        let texts: Vec<String> = types.map(|ty| self.type_name(ty)).collect();
        match texts.is_empty() {
            true => String::new(),
            false => format!("{}<{}>", if is_after_function { "::" } else { "" }, texts.join(", ")),
        }
    }

    fn function_name(&self, id: FunctionId, args: GenericArgs<'db>) -> String {
        let name = &FunctionSignature::of(self.db, id).name;
        self.item_name(id.lookup(self.db).container, name.as_str(), args)
    }

    /// The name of something in a module, an `impl` or a trait. `args`: first
    /// the ones of what it is in, then its own.
    fn item_name(&self, container: ItemContainerId, name: &str, args: GenericArgs<'db>) -> String {
        let own = |from: usize| GenericArgs::new_from_slice(args.as_slice().get(from..).unwrap_or_default());
        let mut out = String::new();
        match container {
            ItemContainerId::ModuleId(module) => {
                let _ = write!(out, "{}::{name}", self.module_name(module));
                self.write_args(&mut out, args, true);
            }
            ItemContainerId::ExternBlockId(block) => {
                let _ = write!(out, "{}::{name}", self.module_name(block.module(self.db)));
            }
            ItemContainerId::ImplId(id) => {
                let count: usize = hir_def::hir::generics::GenericParams::of(self.db, id.into()).len();
                let of_impl: GenericArgs<'db> = GenericArgs::new_from_slice(args.as_slice().get(..count).unwrap_or_default());
                out.push('<');
                if let Ok(ty) = self.fill(self.db.impl_self_ty(id).instantiate_identity().skip_norm_wip(), of_impl) {
                    self.write_type(&mut out, ty);
                }
                if let Some(of) = self.db.impl_trait(id)
                    && let Ok(of) = self.fill(of.instantiate_identity().skip_norm_wip(), of_impl)
                {
                    let _ = write!(out, " as {}", self.trait_name(of.def_id.0));
                    self.write_args(&mut out, GenericArgs::new_from_slice(&of.args.as_slice()[1..]), false);
                }
                let _ = write!(out, ">::{name}");
                self.write_args(&mut out, own(count), true);
            }
            ItemContainerId::TraitId(id) => {
                let count: usize = hir_def::hir::generics::GenericParams::of(self.db, id.into()).len();
                out.push('<');
                if let Some(ty) = args.as_slice().first().and_then(|arg| arg.ty()) {
                    self.write_type(&mut out, ty);
                }
                let _ = write!(out, " as {}", self.trait_name(id));
                self.write_args(&mut out, GenericArgs::new_from_slice(args.as_slice().get(1..count).unwrap_or_default()), false);
                let _ = write!(out, ">::{name}");
                self.write_args(&mut out, own(count), true);
            }
        }
        out
    }

    /// `path::function::{closure#0}`.
    fn closure_name(&self, id: ClosureId<'db>, args: GenericArgs<'db>) -> String {
        let of = id.loc(self.db);
        let place: String = self.places(of.owner.expression_store_owner(self.db)).of_closure(of.expr).to_string();
        let name: String = format!("{}{place}", self.body_name(of.owner, args));
        // A boxed closure from before a change keeps its old table and what it
        // captured. One that captures other things is another function.
        let captured: Ty<'db> = args.as_closure().tupled_upvars_ty();
        match captured.is_unit() {
            true => name,
            false => format!("{name} with {:08x}", rustc_hash::FxBuildHasher.hash_one(self.type_name(captured)) as u32),
        }
    }

    fn body_name(&self, body: InferBodyId<'db>, args: GenericArgs<'db>) -> String {
        match body {
            InferBodyId::DefWithBodyId(DefWithBodyId::FunctionId(id)) => {
                let count: usize = self.arg_count(hir_ty::next_solver::SolverDefId::FunctionId(id));
                self.function_name(id, GenericArgs::new_from_slice(args.as_slice().get(..count).unwrap_or_default()))
            }
            InferBodyId::DefWithBodyId(DefWithBodyId::ConstId(id)) => self.const_name(ConstBody::Const(id), args),
            InferBodyId::DefWithBodyId(DefWithBodyId::StaticId(id)) => self.static_name(id),
            InferBodyId::DefWithBodyId(DefWithBodyId::VariantId(id)) => self.variant_name(id.into(), args),
            InferBodyId::AnonConstId(id) => self.const_name(ConstBody::Anon(id), args),
        }
    }

    fn const_name(&self, body: ConstBody<'db>, args: GenericArgs<'db>) -> String {
        match body {
            ConstBody::Const(id) => {
                let name: String = match &ConstSignature::of(self.db, id).name {
                    Some(name) => name.as_str().to_string(),
                    None => {
                        let module = id.module(self.db);
                        let place: usize = module.def_map(self.db)[module].scope.unnamed_consts().position(|one| one == id).unwrap_or_default();
                        format!("_#{place}")
                    }
                };
                self.item_name(id.lookup(self.db).container, &name, args)
            }
            ConstBody::Anon(id) => {
                let of = id.loc(self.db);
                let mut out: String = format!("{}::{{const {}}}", self.owner_name(of.owner), expr_number(of.expr));
                self.write_args(&mut out, args, true);
                out
            }
        }
    }

    /// Of a constant without a name: what it is written in.
    fn owner_name(&self, owner: ExpressionStoreOwnerId) -> String {
        match owner {
            ExpressionStoreOwnerId::Body(DefWithBodyId::FunctionId(id)) => self.plain_function_name(id),
            ExpressionStoreOwnerId::Body(id) => self.body_name(InferBodyId::DefWithBodyId(id), GenericArgs::empty()),
            ExpressionStoreOwnerId::VariantFields(id) => self.variant_name(id, GenericArgs::empty()),
            ExpressionStoreOwnerId::Signature(id) => match id {
                GenericDefId::AdtId(id) => self.adt_name(id),
                GenericDefId::FunctionId(id) => format!("{} signature", self.plain_function_name(id)),
                GenericDefId::TraitId(id) => self.trait_name(id),
                GenericDefId::ConstId(id) => format!("{} type", self.const_name(ConstBody::Const(id), GenericArgs::empty())),
                GenericDefId::StaticId(id) => format!("{} type", self.static_name(id)),
                GenericDefId::TypeAliasId(id) => {
                    let within: String = match id.lookup(self.db).container {
                        ItemContainerId::ImplId(within) => self.impl_name(within),
                        ItemContainerId::TraitId(within) => self.trait_name(within),
                        _ => self.module_name(id.module(self.db)),
                    };
                    format!("{within}::{}", TypeAliasSignature::of(self.db, id).name.as_str())
                }
                GenericDefId::ImplId(id) => self.impl_name(id),
            },
        }
    }

    /// Where the `impl` is, for something in its first line.
    fn impl_name(&self, id: ImplId) -> String {
        let place: usize = id.module(self.db).def_map(self.db)[id.module(self.db)].scope.impls().position(|one| one == id).unwrap_or_default();
        format!("{}::{{impl#{place}}}", self.module_name(id.module(self.db)))
    }

    pub fn static_name(&self, id: StaticId) -> String {
        let name = &StaticSignature::of(self.db, id).name;
        self.item_name(id.lookup(self.db).container, name.as_str(), GenericArgs::empty())
    }

    fn variant_name(&self, variant: hir_def::VariantId, args: GenericArgs<'db>) -> String {
        let mut out: String = match variant {
            hir_def::VariantId::EnumVariantId(id) => format!("{}::{}", self.adt_name(id.lookup(self.db).parent.into()), self.enum_variant_name(id)),
            hir_def::VariantId::StructId(id) => self.adt_name(id.into()),
            hir_def::VariantId::UnionId(id) => self.adt_name(id.into()),
        };
        self.write_args(&mut out, args, true);
        out
    }

    pub fn enum_variant_name(&self, id: EnumVariantId) -> String {
        id.lookup(self.db).name.as_str().to_string()
    }

    pub fn adt_name(&self, id: AdtId) -> String {
        let (module, name) = match id {
            AdtId::StructId(id) => (id.module(self.db), StructSignature::of(self.db, id).name.as_str().to_string()),
            AdtId::EnumId(id) => (id.module(self.db), EnumSignature::of(self.db, id).name.as_str().to_string()),
            AdtId::UnionId(id) => (id.module(self.db), UnionSignature::of(self.db, id).name.as_str().to_string()),
        };
        format!("{}::{name}", self.module_name(module))
    }

    pub fn trait_name(&self, id: TraitId) -> String {
        format!("{}::{}", self.module_name(id.module(self.db)), TraitSignature::of(self.db, id).name.as_str())
    }

    /// The trait with its type arguments, but for `Self`.
    pub fn trait_ref_name(&self, of: TraitRef<'db>) -> String {
        let mut out: String = self.trait_name(of.def_id.0);
        self.write_args(&mut out, GenericArgs::new_from_slice(&of.args.as_slice()[1..]), false);
        out
    }

    /// With its version where it is neither the project's own nor Rust's: a
    /// program can have two versions of one crate. `symbols::write_names`
    /// names compiled functions the same way.
    pub fn crate_name(&self, krate: Crate) -> String {
        let (about, extra) = (krate.data(self.db), krate.extra_data(self.db));
        let name: String = extra.display_name.as_ref().map_or_else(|| "unnamed".to_string(), |it| it.crate_name().to_string().replace('-', "_"));
        if about.origin.is_lang() {
            return name;
        }
        if !self.is_live(krate) {
            return format!("{name}@{}", extra.version.as_deref().unwrap_or("?"));
        }
        // A package's program and its library may have one name.
        let is_library: bool = matches!(about.target_kind, base_db::TargetKind::Lib { .. });
        if !is_library && self.twice_named.contains(&name) { format!("{name} program") } else { name }
    }

    /// How many type arguments an item takes, with the ones of what it is in.
    pub fn arg_count(&self, id: hir_ty::next_solver::SolverDefId<'db>) -> usize {
        let all: GenericArgs<'db> = GenericArgs::identity_for_item(self.interner(), id);
        all.as_slice().len()
    }

    /// The module's path from its crate on. Of a block with items of its own:
    /// the path of the function it is in.
    fn module_name(&self, module: ModuleIdLt<'db>) -> String {
        if let Some(known) = self.names.modules.borrow().get(&module) {
            return known.clone();
        }
        let name: String = match (module.containing_module(self.db), module.name(self.db), module.block(self.db)) {
            (Some(parent), Some(name), _) => format!("{}::{}", self.module_name(parent), name.as_str()),
            (_, _, Some(block)) => self.block_name(block),
            _ => self.crate_name(module.krate(self.db)),
        };
        self.names.modules.borrow_mut().insert(module, name.clone());
        name
    }

    fn block_name(&self, block: BlockIdLt<'db>) -> String {
        let within: ModuleIdLt<'db> = block.module(self.db);
        // A block in a block is of the same function, which is further out.
        let mut around: Option<ModuleIdLt<'db>> = Some(within);
        while let Some(module) = around.filter(|_| !self.names.block_owners.borrow().contains_key(&block)) {
            self.learn_block_owners(module);
            around = module.block(self.db).map(|block| block.module(self.db));
        }
        let owner: Option<DefWithBodyId> = self.names.block_owners.borrow().get(&block).copied();
        match owner {
            Some(owner) => {
                let args: GenericArgs<'db> = GenericArgs::empty();
                let base: String = match owner {
                    DefWithBodyId::FunctionId(id) => self.plain_function_name(id),
                    other => self.body_name(InferBodyId::DefWithBodyId(other), args),
                };
                base + &self.places(owner.into()).of_block(block)
            }
            // In the length of an array in a type.
            None => format!("{}::{{block {:?}}}", self.module_name(within), block.ast_id(self.db).value),
        }
    }

    /// A function's name with its `impl`'s parameters as they are written:
    /// what rustc puts before the name of an item inside it.
    fn plain_function_name(&self, id: FunctionId) -> String {
        let name: String = FunctionSignature::of(self.db, id).name.as_str().to_string();
        match id.lookup(self.db).container {
            ItemContainerId::ModuleId(module) => format!("{}::{name}", self.module_name(module)),
            container => {
                let args: GenericArgs<'db> = GenericArgs::identity_for_item(self.interner(), hir_ty::next_solver::SolverDefId::FunctionId(id));
                let of_container: usize = match container {
                    ItemContainerId::ImplId(id) => hir_def::hir::generics::GenericParams::of(self.db, id.into()).len(),
                    ItemContainerId::TraitId(id) => hir_def::hir::generics::GenericParams::of(self.db, id.into()).len(),
                    _ => 0,
                };
                self.item_name(container, &name, GenericArgs::new_from_slice(&args.as_slice()[..of_container]))
            }
        }
    }

    fn places(&self, of: ExpressionStoreOwnerId) -> Rc<Places> {
        self.names.places.borrow_mut().entry(of).or_insert_with(|| Rc::new(Places::of(ExpressionStore::of(self.db, of)))).clone()
    }

    fn learn_block_owners(&self, module: ModuleIdLt<'db>) {
        let map: &DefMap = module.def_map(self.db);
        let scope = &map[module].scope;
        let mut owners: Vec<DefWithBodyId> = Vec::new();
        for def in scope.declarations() {
            match def {
                ModuleDefId::FunctionId(id) => owners.push(id.into()),
                ModuleDefId::ConstId(id) => owners.push(id.into()),
                ModuleDefId::StaticId(id) => owners.push(id.into()),
                ModuleDefId::TraitId(id) => owners.extend(id.trait_items(self.db).items.iter().filter_map(|(_, item)| body_of_item(*item))),
                _ => {}
            }
        }
        owners.extend(scope.unnamed_consts().map(DefWithBodyId::from));
        for id in scope.impls() {
            owners.extend(id.impl_items(self.db).items.iter().filter_map(|(_, item)| body_of_item(*item)));
        }
        let mut found = self.names.block_owners.borrow_mut();
        for owner in owners {
            for (block, _) in Body::of(self.db, owner).blocks(self.db) {
                found.insert(block, owner);
            }
        }
    }
}

fn body_of_item(item: AssocItemId) -> Option<DefWithBodyId> {
    match item {
        AssocItemId::FunctionId(id) => Some(id.into()),
        AssocItemId::ConstId(id) => Some(id.into()),
        AssocItemId::TypeAliasId(_) => None,
    }
}

fn expr_number(expr: ExprId) -> u32 {
    expr.into_raw().into_u32()
}
