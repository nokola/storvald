//! What of the project a piece of code is made of: which of its functions, and
//! whether anything at all.
//!
//! Needed to tell what an edit can have changed.

use std::ops::ControlFlow;

use base_db::Crate;
use hir_def::{CallableDefId, AdtId, DefWithBodyId, ExpressionStoreOwnerId, FunctionId, GenericDefId, HasModule, Lookup, TraitId};
use hir_expand::ErasedAstId;
use hir_ty::InferBodyId;
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::{DbInterner, GenericArgs, Ty, TyKind};
use rustc_hash::FxHashSet;
use rustc_type_ir::inherent::{BoundExistentialPredicates as _, IntoKind};
use rustc_type_ir::{TypeSuperVisitable, TypeVisitable, TypeVisitor};
use smallvec::SmallVec;

use super::{CoroutineId, CrateSet, Instance, What, World, source_of, written_for};

/// Something of the project's own source that code is made of: an edit of it
/// changes the code. By its place, which is the same in every crate that a file
/// is in: a library, and the same with its tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Read {
    /// What a function does.
    Body(ErasedAstId),
    /// A function's parameters and what it returns.
    Head(ErasedAstId),
    /// What gives a constant, a static or a variant its value.
    Value(ErasedAstId),
    /// What a struct, a union or an enum has inside, or which functions the tables
    /// of a trait have.
    Type(ErasedAstId),
}

pub type Reads = SmallVec<[Read; 1]>;

/// Where a body is: it is one of these, or is a part of one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Home {
    Body(DefWithBodyId),
    /// For a constant in the type of a parameter: `[u8; 2 * N]`.
    Head(FunctionId),
}

impl Home {
    /// `None`: a constant in the type of a field.
    pub fn of<'db>(db: &'db dyn HirDatabase, body: InferBodyId<'db>) -> Option<Home> {
        match body {
            InferBodyId::DefWithBodyId(id) => Some(Home::Body(id)),
            InferBodyId::AnonConstId(id) => match id.loc(db).owner {
                ExpressionStoreOwnerId::Body(id) => Some(Home::Body(id)),
                ExpressionStoreOwnerId::Signature(GenericDefId::FunctionId(id)) => Some(Home::Head(id)),
                _ => None,
            },
        }
    }

    pub fn read(self, db: &dyn HirDatabase) -> Read {
        match self {
            Home::Body(DefWithBodyId::FunctionId(id)) => Read::Body(id.lookup(db).id.map(|id| id.erase())),
            Home::Body(DefWithBodyId::ConstId(id)) => Read::Value(id.lookup(db).id.map(|id| id.erase())),
            Home::Body(DefWithBodyId::StaticId(id)) => Read::Value(id.lookup(db).id.map(|id| id.erase())),
            Home::Body(DefWithBodyId::VariantId(id)) => Read::Value(id.lookup(db).id.map(|id| id.erase())),
            Home::Head(id) => Read::Head(id.lookup(db).id.map(|id| id.erase())),
        }
    }

    /// Adds it, and the types that a `#[derive]` made it for.
    pub fn add_to(self, db: &dyn HirDatabase, reads: &mut Reads) {
        let read: Read = self.read(db);
        read.add_to(reads);
        written_for(db, read.place().file_id).for_each(|ty| Read::Type(ty).add_to(reads));
    }
}

impl Read {
    pub fn place(self) -> ErasedAstId {
        match self {
            Read::Body(place) | Read::Head(place) | Read::Value(place) | Read::Type(place) => place,
        }
    }

    pub fn add_to(self, reads: &mut Reads) {
        if !reads.contains(&self) {
            reads.push(self);
        }
    }
}

/// What the types of a piece name.
#[derive(Clone, Debug, Default)]
pub struct Mentions {
    /// The functions they name, and the bodies whose closures and `async`
    /// blocks they name: an edit there can change what the closure holds.
    pub reads: Reads,
    /// The project's own crates that they name anything of.
    pub crates: CrateSet,
}

impl<'db> Instance<'db> {
    /// Whether `is_it` says yes to a struct or the like that its types name.
    pub fn names_type(&self, is_it: &mut dyn FnMut(AdtId) -> bool) -> bool {
        let mut is_one = |ty: Ty<'db>| matches!(ty.kind(), TyKind::Adt(of, _) if is_it(of.def_id()));
        let is_own: bool = match self.what {
            What::CallThroughPointer(ty) | What::Drop(ty) | What::DropParts(ty) | What::PutInPlace(ty) | What::Clone(ty) => any_in(ty, &mut is_one),
            _ => false,
        };
        is_own || any_in(self.args, &mut is_one)
    }
}

/// Whether `is_it` says yes to a type or to any it names.
pub fn any_in<'db>(of: impl TypeVisitable<DbInterner<'db>>, is_it: &mut dyn FnMut(Ty<'db>) -> bool) -> bool {
    struct Walk<'a, 'db>(&'a mut dyn FnMut(Ty<'db>) -> bool);
    impl<'db> TypeVisitor<DbInterner<'db>> for Walk<'_, 'db> {
        type Result = ControlFlow<()>;

        fn visit_ty(&mut self, ty: Ty<'db>) -> ControlFlow<()> {
            match (self.0)(ty) {
                true => ControlFlow::Break(()),
                false => ty.super_visit_with(self),
            }
        }
    }
    of.visit_with(&mut Walk(is_it)).is_break()
}

impl<'db> World<'db> {
    /// Whether the type names one of the project's own, a `dyn` type of one of its
    /// traits, or a future: that can have any inside.
    pub fn names_live_type(&self, ty: Ty<'db>) -> bool {
        any_in(ty, &mut |part| match part.kind() {
            TyKind::Coroutine(..) => true,
            TyKind::Dynamic(bounds, _) => bounds.principal().is_some_and(|of| self.is_live(of.skip_binder().def_id.0.krate(self.db))),
            _ => self.is_live_adt(part),
        })
    }

    pub fn mentions(&self, instance: &Instance<'db>) -> Mentions {
        let mut walk = Walk { world: self, found: Mentions::default(), futures: FxHashSet::default() };
        let _ = instance.args.visit_with(&mut walk);
        match instance.what {
            What::CallThroughPointer(ty) | What::Drop(ty) | What::DropParts(ty) | What::PutInPlace(ty) | What::Clone(ty) => _ = walk.visit_ty(ty),
            What::Closure(id) | What::ClosureByValue(id) => walk.closure(id.loc(self.db).owner),
            What::Poll(id) => walk.future(id, instance.args),
            What::Constructor(id) => _ = walk.of_crate(id.module(self.db).krate(self.db)),
            What::Derived { id, .. } => {
                let adt: AdtId = id.loc(self.db).adt;
                if walk.of_crate(adt.krate(self.db)) {
                    Read::Type(source_of(self.db, adt)).add_to(&mut walk.found.reads);
                }
            }
            What::Main(id) | What::CallThroughTable { id, .. } | What::WithoutLocation(id) | What::SelfByAddress(id) => walk.function(id),
            What::Allocator(id) => _ = walk.of_crate(id.krate(self.db)),
            What::BeforeMain(program) => _ = walk.of_crate(program),
            _ => {}
        }
        walk.found
    }

    /// The function a body is, or is a part of.
    pub fn function_of(&self, body: InferBodyId<'db>) -> Option<FunctionId> {
        match Home::of(self.db, body)? {
            Home::Body(DefWithBodyId::FunctionId(id)) | Home::Head(id) => Some(id),
            Home::Body(_) => None,
        }
    }

    /// The crate the piece's source is in. `None`: no source has it.
    pub fn crate_of(&self, instance: &Instance<'db>) -> Option<Crate> {
        Some(self.crate_of_body(self.body_id(instance.what)?))
    }

    pub fn crate_of_body(&self, body: InferBodyId<'db>) -> Crate {
        match body {
            InferBodyId::DefWithBodyId(id) => id.krate(self.db),
            InferBodyId::AnonConstId(id) => match id.loc(self.db).owner {
                ExpressionStoreOwnerId::Body(id) => id.krate(self.db),
                ExpressionStoreOwnerId::Signature(id) => id.krate(self.db),
                ExpressionStoreOwnerId::VariantFields(id) => id.module(self.db).krate(self.db),
            },
        }
    }
}

struct Walk<'a, 'db> {
    world: &'a World<'db>,
    found: Mentions,
    /// Futures seen so far. One may hold a `Box` of another one like it.
    futures: FxHashSet<(CoroutineId<'db>, GenericArgs<'db>)>,
}

impl<'db> Walk<'_, 'db> {
    /// Returns whether the crate is the project's.
    fn of_crate(&mut self, krate: Crate) -> bool {
        let own: CrateSet = self.world.set_of(krate);
        self.found.crates.add(own);
        !own.is_empty()
    }

    fn closure(&mut self, owner: InferBodyId<'db>) {
        let home: Option<Home> = Home::of(self.world.db, owner);
        if self.of_crate(self.world.crate_of_body(owner)) {
            home.into_iter().for_each(|home| home.add_to(self.world.db, &mut self.found.reads));
        }
    }

    fn function(&mut self, id: FunctionId) {
        if self.of_crate(id.krate(self.world.db)) {
            Home::Head(id).add_to(self.world.db, &mut self.found.reads);
        }
    }

    /// An `async` block's future, with those it waits for: an edit of any of
    /// them can change how large it is.
    fn future(&mut self, id: CoroutineId<'db>, args: GenericArgs<'db>) {
        if self.futures.insert((id, args)) {
            self.closure(id.loc(self.world.db).owner);
            for ty in self.world.kept_types(id, args).unwrap_or_default() {
                let _ = self.visit_ty(ty);
            }
        }
    }

    fn of_trait(&mut self, id: TraitId) {
        self.of_crate(id.krate(self.world.db));
    }
}

impl<'db> TypeVisitor<DbInterner<'db>> for Walk<'_, 'db> {
    type Result = ControlFlow<()>;

    fn visit_ty(&mut self, ty: Ty<'db>) -> ControlFlow<()> {
        let db = self.world.db;
        match ty.kind() {
            TyKind::Adt(adt, _) => _ = self.of_crate(adt.def_id().krate(db)),
            TyKind::FnDef(id, _) => match id.0 {
                CallableDefId::FunctionId(id) => self.function(id),
                CallableDefId::StructId(id) => _ = self.of_crate(id.krate(db)),
                CallableDefId::EnumVariantId(id) => _ = self.of_crate(id.lookup(db).parent.krate(db)),
            },
            TyKind::Closure(id, _) => self.closure(id.0.loc(db).owner),
            TyKind::Coroutine(id, args) => self.future(id.0, args),
            TyKind::Dynamic(traits, _) => traits.iter().for_each(|one| match one.skip_binder() {
                rustc_type_ir::ExistentialPredicate::Trait(one) => self.of_trait(one.def_id.0),
                rustc_type_ir::ExistentialPredicate::AutoTrait(id) => self.of_trait(id.0),
                rustc_type_ir::ExistentialPredicate::Projection(_) => {}
            }),
            _ => {}
        }
        ty.super_visit_with(self)
    }
}
