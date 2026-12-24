//! What the code goes by: which functions it calls, which types its values
//! have, which traits either needs.
//!
//! Needed to tell which crates hold none of it (`project::needed`).

use std::ops::ControlFlow;

use base_db::Crate;
use hir_def::expr_store::{Body, ExpressionStore};
use hir_def::hir::type_ref::TypeRef;
use hir_def::hir::{Expr, Pat};
use hir_def::nameres::crate_def_map;
use hir_def::nameres::diagnostics::{DefDiagnostic, DefDiagnosticKind};
use hir_def::resolver::{HasResolver, Resolver, TypeNs};
use hir_def::{AdtId, CallableDefId, ConstId, DefWithBodyId, ExpressionStoreOwnerId, FunctionId, GenericDefId, HasModule, ImplId, ItemContainerId, Lookup, ModuleDefId, ModuleId, StaticId, TraitId, TypeAliasId, VariantId};
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::{Clause, DbInterner, SolverDefId, StoredTy, Ty, TyKind};
use hir_ty::{GenericPredicates, InferBodyId};
use rustc_hash::{FxHashMap, FxHashSet};
use rustc_type_ir::inherent::{GenericArgs as _, IntoKind};
use rustc_type_ir::{ClauseKind, ExistentialPredicate, TypeSuperVisitable, TypeVisitable, TypeVisitor};

use super::{BodyKey, Instance, What, World};
use crate::steps::{Built, ConstBody};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UsedItem {
    Function(FunctionId),
    Type(AdtId),
    Trait(TraitId),
    Impl(ImplId),
    Const(ConstId),
    Static(StaticId),
    /// `type Name = …;`
    Alias(TypeAliasId),
}

/// What code goes by.
#[derive(Default)]
pub struct Used {
    pub items: FxHashSet<UsedItem>,
    /// The types it has values of.
    types: FxHashSet<StoredTy>,
    /// Bodies that no edit changes.
    lasting: FxHashSet<BodyKey<'static>>,
    /// Those whose source names something that is not there. What rust-analyzer
    /// says of them can be wrong without a word: a bound on a trait it does not
    /// find holds for every type.
    pub unsure: FxHashSet<UsedItem>,
}

impl Used {
    pub fn body_count(&self) -> usize {
        self.lasting.len()
    }

    /// See `UseOf::lasting_body`.
    pub fn has_body(&self, body: &BodyKey<'static>) -> bool {
        self.lasting.contains(body)
    }

    pub fn extend(&mut self, more: Used) {
        self.items.extend(more.items);
        self.types.extend(more.types);
        self.lasting.extend(more.lasting);
        self.unsure.extend(more.unsure);
    }
}

impl UsedItem {
    pub fn krate(self, db: &dyn HirDatabase) -> Crate {
        match self {
            UsedItem::Function(id) => id.krate(db),
            UsedItem::Type(id) => id.krate(db),
            UsedItem::Trait(id) => id.krate(db),
            UsedItem::Impl(id) => id.krate(db),
            UsedItem::Const(id) => id.krate(db),
            UsedItem::Static(id) => id.krate(db),
            UsedItem::Alias(id) => id.krate(db),
        }
    }

    /// As a module names it. `None`: an `impl` has no name.
    pub fn in_module(self) -> Option<ModuleDefId> {
        Some(match self {
            UsedItem::Function(id) => id.into(),
            UsedItem::Type(id) => id.into(),
            UsedItem::Trait(id) => id.into(),
            UsedItem::Const(id) => id.into(),
            UsedItem::Static(id) => id.into(),
            UsedItem::Alias(id) => id.into(),
            UsedItem::Impl(_) => return None,
        })
    }

    fn generics(self) -> GenericDefId {
        match self {
            UsedItem::Function(id) => id.into(),
            UsedItem::Type(id) => id.into(),
            UsedItem::Trait(id) => id.into(),
            UsedItem::Impl(id) => id.into(),
            UsedItem::Const(id) => id.into(),
            UsedItem::Static(id) => id.into(),
            UsedItem::Alias(id) => id.into(),
        }
    }

    fn container(self, world: &World<'_>) -> Option<ItemContainerId> {
        match self {
            UsedItem::Function(id) => Some(id.lookup(world.db).container),
            UsedItem::Const(id) => Some(id.lookup(world.db).container),
            _ => None,
        }
    }
}

impl<'db> World<'db> {
    /// The types whose layout it was asked for so far.
    pub fn laid_out(&self) -> Vec<StoredTy> {
        self.layouts.borrow().keys().map(|ty| ty.store()).collect()
    }

    /// To find what code goes by. `known`: what is not to be told again.
    pub fn use_of<'a>(&'a self, known: &'a Used) -> UseOf<'a, 'db> {
        UseOf { world: self, known, found: Used::default(), new: Vec::new(), in_bodies: FxHashSet::default(), with_unknown: FxHashMap::default() }
    }
}

fn is_unknown_use(one: &DefDiagnostic) -> bool {
    matches!(one.kind, DefDiagnosticKind::UnresolvedImport { .. } | DefDiagnosticKind::UnresolvedExternCrate { .. })
}

/// Finds what code goes by that has what it is told of.
pub struct UseOf<'a, 'db> {
    world: &'a World<'db>,
    known: &'a Used,
    found: Used,
    /// Those of `found` whose own signature was not looked at.
    new: Vec<UsedItem>,
    in_bodies: FxHashSet<DefWithBodyId>,
    /// The modules of a crate that have a `use` of something that is not there.
    with_unknown: FxHashMap<Crate, FxHashSet<ModuleId>>,
}

impl<'db> UseOf<'_, 'db> {
    /// With all that the signatures and bounds of it name. The project's own is
    /// not told.
    pub fn found(mut self) -> Used {
        while let Some(item) = self.new.pop() {
            self.what_it_names(item);
        }
        let is_foreign = |item: &UsedItem| !self.world.is_live(item.krate(self.world.db));
        let mut found: Used = self.found;
        found.items.retain(is_foreign);
        found.unsure.retain(is_foreign);
        found
    }

    /// The code has a value of this type.
    ///
    /// All types that such a value is made of count too: without any of them its
    /// size could not be told.
    pub fn value(&mut self, ty: Ty<'db>) {
        self.memory_of(ty);
    }

    /// `built`: the steps of `of`.
    pub fn body(&mut self, of: BodyKey<'db>, built: &Built<'db>) {
        self.names_in_body(of);
        let steps = std::iter::once(&built.steps).chain(&built.promoted).chain(built.coroutine.as_ref().map(|one| &one.at_drop));
        steps.flat_map(|steps| &steps.locals).for_each(|local| _ = self.visit_ty(local.ty));
    }

    /// As `body`, for one that stays the same as long as the project is open.
    pub fn lasting_body(&mut self, of: BodyKey<'db>, built: &Built<'db>) {
        // SAFETY: the types in it live as long as the database, as in
        // `made::kept`.
        let key: BodyKey<'static> = unsafe { std::mem::transmute::<BodyKey<'db>, BodyKey<'static>>(of) };
        if !self.known.lasting.contains(&key) && self.found.lasting.insert(key) {
            self.body(of, built);
        }
    }

    fn add(&mut self, item: UsedItem) {
        if !self.known.items.contains(&item) && self.found.items.insert(item) {
            self.new.push(item);
        }
    }

    /// The code calls it, or links to it.
    pub fn instance(&mut self, instance: &Instance<'db>) {
        _ = instance.args.visit_with(self);
        match instance.what {
            What::CallThroughPointer(ty) | What::Drop(ty) | What::DropParts(ty) | What::Clone(ty) => _ = self.visit_ty(ty),
            What::CallThroughTable { id, .. } | What::WithoutLocation(id) | What::SelfByAddress(id) | What::Main(id) => self.add(UsedItem::Function(id)),
            What::Constructor(id) => self.variant(id),
            What::Derived { id, .. } => {
                let of = id.loc(self.world.db);
                self.add(UsedItem::Type(of.adt));
                if let Some(id) = of.trait_.get_id(self.world.lang_items()) {
                    self.add(UsedItem::Trait(id));
                }
            }
            what => match what.body() {
                Some(BodyKey::Function(id)) => self.add(UsedItem::Function(id)),
                Some(BodyKey::Const(ConstBody::Const(id))) => self.add(UsedItem::Const(id)),
                Some(BodyKey::Static(id)) => self.add(UsedItem::Static(id)),
                // A part of a body, which is there itself.
                _ => {}
            },
        }
    }

    fn memory_of(&mut self, ty: Ty<'db>) {
        if self.known.types.contains(&ty.store()) || !self.found.types.insert(ty.store()) {
            return;
        }
        _ = self.visit_ty(ty);
        let world: &World<'db> = self.world;
        match ty.kind() {
            TyKind::Adt(adt, args) => {
                let variants: Vec<VariantId> = match adt.def_id() {
                    AdtId::StructId(id) => vec![id.into()],
                    AdtId::UnionId(id) => vec![id.into()],
                    AdtId::EnumId(id) => id.enum_variants(world.db).variants.values().map(|&(variant, _)| variant.into()).collect(),
                };
                for variant in variants {
                    self.names_in(ExpressionStoreOwnerId::VariantFields(variant), UsedItem::Type(adt.def_id()));
                    for (_, field) in world.db.field_types(variant).iter() {
                        let declared: Ty<'db> = field.ty().instantiate_identity().skip_norm_wip();
                        _ = self.visit_ty(declared);
                        world.fill(declared, args).into_iter().for_each(|ty| self.memory_of(ty));
                    }
                }
            }
            TyKind::Tuple(items) => items.iter().for_each(|ty| self.memory_of(ty)),
            TyKind::Closure(_, args) => self.memory_of(args.as_closure().tupled_upvars_ty()),
            TyKind::Coroutine(id, args) => {
                self.memory_of(args.as_coroutine().tupled_upvars_ty());
                world.kept_types(id.0, args).into_iter().flatten().for_each(|ty| self.memory_of(ty));
            }
            TyKind::Array(item, _) | TyKind::Slice(item) => self.memory_of(item),
            // How wide it is, the last field of the last field says.
            TyKind::Ref(_, to, _) | TyKind::RawPtr(to, _) => {
                if let TyKind::Adt(adt, _) = to.kind()
                    && let AdtId::StructId(id) = adt.def_id()
                    && let Some(last) = VariantId::from(id).fields(world.db).fields().len().checked_sub(1)
                {
                    world.field_type(to, None, last as u32).into_iter().for_each(|ty| self.memory_of(ty));
                }
            }
            _ => {}
        }
    }

    fn names_in_body(&mut self, of: BodyKey<'db>) {
        // A closure is a part of the body around it.
        let Some(InferBodyId::DefWithBodyId(id)) = self.world.body_id(of.into()) else { return };
        let item: UsedItem = match id {
            DefWithBodyId::FunctionId(id) => UsedItem::Function(id),
            DefWithBodyId::ConstId(id) => UsedItem::Const(id),
            DefWithBodyId::StaticId(id) => UsedItem::Static(id),
            DefWithBodyId::VariantId(_) => return,
        };
        if !self.in_bodies.insert(id) {
            return;
        }
        self.add(item);
        self.names_in(ExpressionStoreOwnerId::Body(id), item);
        let db = self.world.db;
        // The traits whose methods it can call.
        let mut inner = Body::of(db, id).blocks(db).map(|(_, map)| map);
        if inner.any(|map| map.diagnostics().iter().any(is_unknown_use)) || self.has_unknown_use(id.module(db)) {
            self.found.unsure.insert(item);
        }
    }

    fn has_unknown_use(&mut self, of: ModuleId) -> bool {
        let db = self.world.db;
        let krate: Crate = of.krate(db);
        let all = || crate_def_map(db, krate).diagnostics().iter().filter(|one| is_unknown_use(one)).map(|one| one.in_module).collect();
        self.with_unknown.entry(krate).or_insert_with(all).contains(&of)
    }

    /// Finds each `type Name = …;` that this part of `of` names: a type does not
    /// say what name it was written with. Finds out, too, whether each type
    /// there has one that is known.
    fn names_in(&mut self, part: ExpressionStoreOwnerId, of: UsedItem) {
        let db = self.world.db;
        let store: &ExpressionStore = ExpressionStore::of(db, part);
        let in_types = store.types.iter().filter_map(|(_, ty)| if let TypeRef::Path(path) = ty { Some((path, true)) } else { None });
        let in_exprs = store.exprs().filter_map(|(_, expr)| match expr {
            Expr::Path(path) | Expr::RecordLit { path, .. } => Some((path, false)),
            _ => None,
        });
        let in_pats = store.pats().filter_map(|(_, pat)| match pat {
            Pat::Path(path) | Pat::Record { path, .. } | Pat::TupleStruct { path, .. } => Some((path, false)),
            _ => None,
        });
        let mut paths = in_types.chain(in_exprs).chain(in_pats).peekable();
        if paths.peek().is_none() {
            return;
        }
        let resolver: Resolver<'db> = part.resolver(db);
        for (path, is_type) in paths {
            match resolver.resolve_path_in_type_ns(db, path) {
                Some((TypeNs::TypeAliasId(id), ..)) => self.add(UsedItem::Alias(id)),
                None | Some((TypeNs::ModuleId(_), ..)) if is_type => _ = self.found.unsure.insert(of),
                _ => {}
            }
        }
    }

    fn variant(&mut self, id: VariantId) {
        let of: AdtId = match id {
            VariantId::EnumVariantId(id) => id.lookup(self.world.db).parent.into(),
            VariantId::StructId(id) => id.into(),
            VariantId::UnionId(id) => id.into(),
        };
        self.add(UsedItem::Type(of));
    }

    fn what_it_names(&mut self, item: UsedItem) {
        let db = self.world.db;
        match item.container(self.world) {
            Some(ItemContainerId::ImplId(id)) => self.add(UsedItem::Impl(id)),
            Some(ItemContainerId::TraitId(id)) => self.add(UsedItem::Trait(id)),
            _ => {}
        }
        match item {
            UsedItem::Function(id) => {
                _ = db.callable_item_signature(CallableDefId::FunctionId(id)).skip_binder().visit_with(self);
            }
            UsedItem::Impl(id) => {
                _ = db.impl_self_ty(id).skip_binder().visit_with(self);
                if let Some(of) = db.impl_trait(id) {
                    let of = of.skip_binder();
                    self.add(UsedItem::Trait(of.def_id.0));
                    _ = of.args.visit_with(self);
                }
            }
            UsedItem::Alias(id) => _ = db.ty(id.into()).skip_binder().visit_with(self),
            _ => {}
        }
        self.names_in(ExpressionStoreOwnerId::Signature(item.generics()), item);
        let bounds: Vec<Clause<'db>> = GenericPredicates::query_all(db, item.generics()).skip_binder().collect();
        bounds.into_iter().for_each(|bound| self.bound(bound));
    }

    fn bound(&mut self, bound: Clause<'db>) {
        match bound.kind().skip_binder() {
            ClauseKind::Trait(of) => self.add(UsedItem::Trait(of.trait_ref.def_id.0)),
            ClauseKind::Projection(of) => self.alias(of.projection_term.def_id()),
            _ => {}
        }
        _ = bound.visit_with(self);
    }

    fn alias(&mut self, id: SolverDefId) {
        if let SolverDefId::TypeAliasId(id) = id
            && let ItemContainerId::TraitId(of) = id.lookup(self.world.db).container
        {
            self.add(UsedItem::Trait(of));
        }
    }
}

impl<'db> TypeVisitor<DbInterner<'db>> for UseOf<'_, 'db> {
    type Result = ControlFlow<()>;

    fn visit_ty(&mut self, ty: Ty<'db>) -> ControlFlow<()> {
        match ty.kind() {
            TyKind::Adt(adt, _) => self.add(UsedItem::Type(adt.def_id())),
            TyKind::FnDef(id, _) => match id.0 {
                CallableDefId::FunctionId(id) => self.add(UsedItem::Function(id)),
                CallableDefId::StructId(id) => self.variant(id.into()),
                CallableDefId::EnumVariantId(id) => self.variant(id.into()),
            },
            TyKind::Dynamic(bounds, _) => bounds.iter().for_each(|bound| match bound.skip_binder() {
                ExistentialPredicate::Trait(of) => self.add(UsedItem::Trait(of.def_id.0)),
                ExistentialPredicate::AutoTrait(id) => self.add(UsedItem::Trait(id.0)),
                ExistentialPredicate::Projection(_) => {}
            }),
            TyKind::Closure(id, _) => {
                if let Some(id) = self.world.function_of(id.0.loc(self.world.db).owner) {
                    self.add(UsedItem::Function(id));
                }
            }
            _ => {}
        }
        ty.super_visit_with(self)
    }
}
