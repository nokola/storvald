//! Writes the name of a function, a closure, a constant, or a module.

use std::fmt::Write as _;

use hir_def::hir::ExprId;
use hir_def::signatures::{ConstSignature, FunctionSignature, StaticSignature, TraitSignature, TypeAliasSignature};
use hir_def::{BlockIdLt, DefWithBodyId, ExpressionStoreOwnerId, FunctionId, GenericDefId, HasModule, ImplId, ItemContainerId, Lookup, ModuleIdLt, StaticId, TraitId, VariantId};
use hir_ty::InferBodyId;
use hir_ty::next_solver::{GenericArgs, SolverDefId, TraitRef, Ty, TyKind};
use rustc_type_ir::ExistentialPredicate;
use rustc_type_ir::inherent::{GenericArgs as _, IntoKind};

use super::{ClosureId, CoroutineId};
use super::spell::{Speller, Spelling};
use crate::steps::ConstBody;

impl<'db> Speller<'_, 'db> {
    pub fn function(&mut self, id: FunctionId, args: GenericArgs<'db>) {
        let name = &FunctionSignature::of(self.world.db, id).name;
        self.item(id.lookup(self.world.db).container, name.as_str(), args, Some(id.into()));
    }

    /// Something in a module, an `impl` or a trait. `args`: first the ones of
    /// what it is in, then its own.
    fn item(&mut self, container: ItemContainerId, name: &str, args: GenericArgs<'db>, id: Option<GenericDefId>) {
        let from: usize = match container {
            ItemContainerId::ModuleId(_) | ItemContainerId::ExternBlockId(_) => 0,
            ItemContainerId::ImplId(id) => self.count_of(id.into()),
            ItemContainerId::TraitId(id) => self.count_of(id.into()),
        };
        self.container(container, GenericArgs::new_from_slice(args.as_slice().get(..from).unwrap_or_default()));
        self.text("::");
        self.text(name);
        if !matches!(container, ItemContainerId::ExternBlockId(_)) {
            self.args(args, from, id, true);
        }
    }

    fn container(&mut self, container: ItemContainerId, args: GenericArgs<'db>) {
        match container {
            ItemContainerId::ModuleId(module) => self.module(module),
            ItemContainerId::ExternBlockId(block) => self.module(block.module(self.world.db)),
            ItemContainerId::ImplId(id) => {
                let db = self.world.db;
                let this: Option<Ty<'db>> = self.world.fill(db.impl_self_ty(id).instantiate_identity().skip_norm_wip(), args).ok();
                let of: Option<TraitRef<'db>> = db.impl_trait(id).and_then(|of| self.world.fill(of.instantiate_identity().skip_norm_wip(), args).ok());
                self.impl_(id, this, of);
            }
            ItemContainerId::TraitId(id) => {
                self.text("<");
                if let Some(ty) = args.as_slice().first().and_then(|arg| arg.ty()) {
                    self.ty(ty);
                }
                self.text(" as ");
                self.trait_(id);
                self.args(args, 1, Some(id.into()), false);
                self.text(">");
            }
        }
    }

    /// `<u8 as Clone>`.
    fn impl_(&mut self, id: ImplId, this: Option<Ty<'db>>, of: Option<TraitRef<'db>>) {
        let is_elsewhere: bool = self.is_type_name() && !self.is_beside(id, this, of);
        let is_bare: bool = self.is_type_name() && !is_elsewhere && of.is_none() && this.is_some_and(|this| matches!(this.kind(), TyKind::Adt(..) | TyKind::Foreign(_)));
        if is_elsewhere {
            self.module(id.module(self.world.db));
            self.text("::");
        }
        self.text(match (is_bare, is_elsewhere) {
            (true, _) => "",
            (_, true) => "<impl ",
            _ => "<",
        });
        if let Some(this) = this.filter(|_| !is_elsewhere) {
            self.ty(this);
        }
        if let Some(of) = of {
            self.text(if is_elsewhere { "" } else { " as " });
            self.trait_(of.def_id.0);
            self.args(of.args, 1, Some(of.def_id.0.into()), false);
            self.text(if is_elsewhere { " for " } else { "" });
        }
        if let Some(this) = this.filter(|_| is_elsewhere) {
            self.ty(this);
        }
        self.text(if is_bare { "" } else { ">" });
    }

    /// Whether the `impl` is in the module of its type or its trait. One that
    /// is not has its own module in what `type_name` answers.
    fn is_beside(&self, id: ImplId, this: Option<Ty<'db>>, of: Option<TraitRef<'db>>) -> bool {
        let db = self.world.db;
        let module: ModuleIdLt<'db> = id.module(db);
        of.is_some_and(|of| of.def_id.0.module(db) == module) || this.and_then(|this| self.module_of_type(this)) == Some(module)
    }

    fn module_of_type(&self, ty: Ty<'db>) -> Option<ModuleIdLt<'db>> {
        let db = self.world.db;
        match ty.kind() {
            TyKind::Adt(adt, _) => Some(self.world.module_of_adt(adt.def_id())),
            TyKind::Foreign(id) => Some(id.0.module(db)),
            TyKind::Dynamic(bounds, _) => bounds.as_slice().iter().find_map(|bound| match bound.skip_binder() {
                ExistentialPredicate::Trait(it) => Some(it.def_id.0.module(db)),
                _ => None,
            }),
            TyKind::Array(of, _) | TyKind::Slice(of) | TyKind::RawPtr(of, _) | TyKind::Ref(_, of, _) => self.module_of_type(of),
            TyKind::Tuple(items) => items.as_slice().iter().find_map(|item| self.module_of_type(*item)),
            _ => None,
        }
    }

    /// `path::function::{closure#0}`.
    pub fn closure(&mut self, id: ClosureId<'db>, args: GenericArgs<'db>) {
        let of = id.loc(self.world.db);
        self.expression(of.owner, of.expr, args);
        if !self.is_type_name() {
            self.text(&self.world.mark_of_closure(id, args));
        }
    }

    /// An `async` block, for its type and its `poll`: as a closure.
    pub fn future(&mut self, id: CoroutineId<'db>, args: GenericArgs<'db>) {
        let of = id.loc(self.world.db);
        self.expression(of.owner, of.expr, args);
        if !self.is_type_name() {
            self.text(&self.world.mark_of_future(id, args));
        }
    }

    fn expression(&mut self, owner: InferBodyId<'db>, expr: ExprId, args: GenericArgs<'db>) {
        self.body(owner, args);
        let place: String = self.world.places(owner.expression_store_owner(self.world.db)).of_closure(expr).to_string();
        self.place(&place);
    }

    /// Where in a body something is, as `Places` has it.
    fn place(&mut self, place: &str) {
        if !self.is_type_name() {
            return self.text(place);
        }
        for part in place.split("::").filter(|part| !part.is_empty()) {
            self.text(match part {
                _ if part.starts_with("{closure") => "::{{closure}}",
                _ if part.starts_with("{K") => "::{{constant}}",
                _ => "",
            });
        }
    }

    pub fn body(&mut self, body: InferBodyId<'db>, args: GenericArgs<'db>) {
        match body {
            InferBodyId::DefWithBodyId(DefWithBodyId::FunctionId(id)) => {
                let count: usize = self.world.arg_count(SolverDefId::FunctionId(id));
                self.function(id, GenericArgs::new_from_slice(args.as_slice().get(..count).unwrap_or_default()));
            }
            InferBodyId::DefWithBodyId(DefWithBodyId::ConstId(id)) => self.const_item(ConstBody::Const(id), args),
            InferBodyId::DefWithBodyId(DefWithBodyId::StaticId(id)) => self.static_(id),
            InferBodyId::DefWithBodyId(DefWithBodyId::VariantId(id)) => self.variant(id.into(), args),
            InferBodyId::AnonConstId(id) => self.const_item(ConstBody::Anon(id), args),
        }
    }

    pub fn const_item(&mut self, body: ConstBody<'db>, args: GenericArgs<'db>) {
        let db = self.world.db;
        match body {
            ConstBody::Const(id) => {
                let name: String = match &ConstSignature::of(db, id).name {
                    Some(name) => name.as_str().to_string(),
                    None => {
                        let module = id.module(db);
                        let place: usize = module.def_map(db)[module].scope.unnamed_consts().position(|one| one == id).unwrap_or_default();
                        format!("_#{place}")
                    }
                };
                self.item(id.lookup(db).container, &name, args, Some(id.into()));
            }
            ConstBody::Anon(id) => {
                let of = id.loc(db);
                self.owner(of.owner);
                _ = write!(self.out, "::{{const {}}}", expr_number(of.expr));
                self.args(args, 0, None, true);
            }
        }
    }

    /// Of a constant without a name: what it is written in.
    fn owner(&mut self, owner: ExpressionStoreOwnerId) {
        let none: GenericArgs<'db> = GenericArgs::empty();
        match owner {
            ExpressionStoreOwnerId::Body(DefWithBodyId::FunctionId(id)) => self.plain_function(id),
            ExpressionStoreOwnerId::Body(id) => self.body(InferBodyId::DefWithBodyId(id), none),
            ExpressionStoreOwnerId::VariantFields(id) => self.variant(id, none),
            ExpressionStoreOwnerId::Signature(id) => match id {
                GenericDefId::AdtId(id) => self.adt(id),
                GenericDefId::FunctionId(id) => {
                    self.plain_function(id);
                    self.text(" signature");
                }
                GenericDefId::TraitId(id) => self.trait_(id),
                GenericDefId::ConstId(id) => {
                    self.const_item(ConstBody::Const(id), none);
                    self.text(" type");
                }
                GenericDefId::StaticId(id) => {
                    self.static_(id);
                    self.text(" type");
                }
                GenericDefId::TypeAliasId(id) => {
                    match id.lookup(self.world.db).container {
                        ItemContainerId::ImplId(within) => self.impl_place(within),
                        ItemContainerId::TraitId(within) => self.trait_(within),
                        _ => self.module(id.module(self.world.db)),
                    }
                    self.text("::");
                    self.text(TypeAliasSignature::of(self.world.db, id).name.as_str());
                }
                GenericDefId::ImplId(id) => self.impl_place(id),
            },
        }
    }

    /// Where the `impl` is, for something in its first line.
    fn impl_place(&mut self, id: ImplId) {
        let db = self.world.db;
        let module: ModuleIdLt<'db> = id.module(db);
        let place: usize = module.def_map(db)[module].scope.impls().position(|one| one == id).unwrap_or_default();
        self.module(module);
        _ = write!(self.out, "::{{impl#{place}}}");
    }

    pub fn static_(&mut self, id: StaticId) {
        let name = &StaticSignature::of(self.world.db, id).name;
        self.item(id.lookup(self.world.db).container, name.as_str(), GenericArgs::empty(), None);
    }

    pub fn variant(&mut self, variant: VariantId, args: GenericArgs<'db>) {
        let adt: hir_def::AdtId = match variant {
            VariantId::EnumVariantId(id) => id.lookup(self.world.db).parent.into(),
            VariantId::StructId(id) => id.into(),
            VariantId::UnionId(id) => id.into(),
        };
        self.adt(adt);
        // `type_name` has `Option<u8>::Some`, a symbol `Option::Some::<u8>`.
        if self.is_type_name() {
            self.args(args, 0, Some(adt.into()), false);
        }
        if let VariantId::EnumVariantId(id) = variant {
            self.text("::");
            self.text(&self.world.enum_variant_name(id));
        }
        if !self.is_type_name() {
            self.args(args, 0, None, true);
        }
    }

    pub fn trait_(&mut self, id: TraitId) {
        self.module(id.module(self.world.db));
        self.text("::");
        self.text(TraitSignature::of(self.world.db, id).name.as_str());
    }

    /// The module's path from its crate on. Of a block with items of its own:
    /// the path of the function it is in.
    pub fn module(&mut self, module: ModuleIdLt<'db>) {
        if matches!(self.spelling, Spelling::Symbol | Spelling::Identity) {
            return self.text(&self.world.module_name(module));
        }
        let db = self.world.db;
        match (module.containing_module(db), module.name(db), module.block(db)) {
            (Some(parent), Some(name), _) => {
                self.module(parent);
                self.text("::");
                self.text(name.as_str());
            }
            (_, _, Some(block)) => self.block(block),
            _ if self.is_type_name() => self.text(&self.world.short_crate_name(module.krate(db))),
            _ => self.text(&self.world.crate_name(module.krate(db))),
        }
    }

    pub fn block(&mut self, block: BlockIdLt<'db>) {
        let Some(owner) = self.world.owner_of_block(block) else {
            // In the length of an array in a type.
            self.module(block.module(self.world.db));
            _ = write!(self.out, "::{{block {:?}}}", block.ast_id(self.world.db).value);
            return;
        };
        match owner {
            DefWithBodyId::FunctionId(id) => self.plain_function(id),
            other => self.body(InferBodyId::DefWithBodyId(other), GenericArgs::empty()),
        }
        let places = self.world.places(owner.into());
        let place: String = if self.spelling == Spelling::Static { places.around(block).to_string() } else { places.of_block(block) };
        self.place(&place);
    }

    /// A function with its `impl`'s parameters as they are written: what rustc
    /// puts before the name of an item inside it.
    fn plain_function(&mut self, id: FunctionId) {
        let container = id.lookup(self.world.db).container;
        let name = &FunctionSignature::of(self.world.db, id).name;
        if let ItemContainerId::TraitId(of) = container {
            self.trait_(of);
            self.text("::");
            return self.text(name.as_str());
        }
        let args: GenericArgs<'db> = GenericArgs::identity_for_item(self.world.interner(), SolverDefId::FunctionId(id));
        let count: usize = match container {
            ItemContainerId::ImplId(id) => self.count_of(id.into()),
            _ => 0,
        };
        self.item(container, name.as_str(), GenericArgs::new_from_slice(&args.as_slice()[..count]), None);
    }
}

fn expr_number(expr: ExprId) -> u32 {
    expr.into_raw().into_u32()
}
