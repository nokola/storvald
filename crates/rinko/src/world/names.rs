//! What a function, a type or a constant is called.
//!
//! Needed twice: a compiled function is found by its name (`Compiled`), and a
//! live function keeps its name from one change to the next. `spell` and
//! `spell_items` write the names.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

use base_db::Crate;
use hir_def::expr_store::{Body, ExpressionStore};
use hir_def::nameres::DefMap;
use hir_def::signatures::{EnumSignature, StructSignature, UnionSignature};
use hir_def::{AdtId, AssocItemId, BlockIdLt, DefWithBodyId, EnumVariantId, ExpressionStoreOwnerId, HasModule, Lookup, ModuleDefId, ModuleIdLt, StaticId, TraitId};
use hir_ide::display::{DisplayTarget, HirDisplay};
use hir_ty::next_solver::{GenericArgs, SolverDefId, TraitRef, Ty};
use rinko_player::name::{Name, without_marks};
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::GenericArgs as _;

use super::places::Places;
use super::spell::{Speller, Spelling};
use super::{Instance, What, World, live_crates};
use crate::refusal::cut;

#[derive(Default)]
pub(super) struct Names<'db> {
    of: RefCell<FxHashMap<Instance<'db>, Name>>,
    modules: RefCell<FxHashMap<ModuleIdLt<'db>, String>>,
    /// Which function a block with items of its own is in.
    block_owners: RefCell<FxHashMap<BlockIdLt<'db>, DefWithBodyId>>,
    places: RefCell<FxHashMap<ExpressionStoreOwnerId, Rc<Places>>>,
}

impl<'db> World<'db> {
    /// Every instance whose name it was asked for so far.
    pub fn named(&self) -> Vec<Instance<'db>> {
        self.names.of.borrow().keys().copied().collect()
    }

    /// The instance's name. The same in every change, and no two share one.
    pub fn name(&self, instance: &Instance<'db>) -> Name {
        if let Some(known) = self.names.of.borrow().get(instance) {
            return *known;
        }
        let name: Name = self.make_name(instance).into();
        if !self.marks.is_inside() {
            self.names.of.borrow_mut().insert(*instance, name);
        }
        name
    }

    /// The name for a message.
    pub fn shown_name(&self, instance: &Instance<'db>) -> String {
        cut(&without_marks(&self.name(instance)))
    }

    fn make_name(&self, instance: &Instance<'db>) -> String {
        let args: GenericArgs<'db> = instance.args;
        let spelled = |write: &dyn Fn(&mut Speller<'_, 'db>)| self.spelled(Spelling::Symbol, write);
        match instance.what {
            What::Function(id) => spelled(&|to| to.function(id, args)) + &self.mark_of_function(id, args),
            What::Closure(id) => spelled(&|to| to.closure(id, args)),
            What::Poll(id) => spelled(&|to| to.future(id, args)),
            What::ClosureByValue(id) => spelled(&|to| to.closure(id, args)) + " by value",
            What::CallThroughPointer(ty) => format!("call `{}`", self.type_name(ty)),
            What::CallThroughTable { id, .. } => spelled(&|to| to.function(id, args)) + " through its table" + &self.mark_of_function(id, args),
            What::WithoutLocation(id) => spelled(&|to| to.function(id, args)) + " without location" + &self.mark_of_function(id, args),
            What::SelfByAddress(id) => spelled(&|to| to.function(id, args)) + " of `self` by address" + &self.mark_of_function(id, args),
            What::Main(id) => format!("run {}", spelled(&|to| to.function(id, args))),
            What::BeforeMain(program) => format!("before main {}", self.crate_name(program)),
            What::Allocator(id) => format!("allocator {}", self.static_name(id)),
            What::Constructor(variant) => format!("make {}", spelled(&|to| to.variant(variant, args))),
            What::Drop(ty) => format!("drop `{}`", self.type_name(ty)),
            What::DropParts(ty) => format!("drop the parts of `{}`", self.type_name(ty)),
            What::PutInPlace(ty) => format!("put in place `{}`", self.type_name(ty)),
            What::Clone(ty) => format!("clone `{}`", self.type_name(ty)),
            What::Derived { id, method } => spelled(&|to| {
                let of = id.loc(self.db);
                to.text("derived <");
                to.adt(of.adt);
                _ = write!(to.out, " as {}>::{method:?}", of.trait_.name().as_str());
                to.args(args, 0, None, true);
            }),
            What::Const(body) => format!("const {}", spelled(&|to| to.const_item(body, args))),
            What::Static(id) => self.static_name(id),
            What::Promoted { of, index } => format!("{} piece {index}", self.make_name(&Instance { what: of.into(), args })),
        }
    }

    pub(super) fn spelled(&self, spelling: Spelling, write: impl Fn(&mut Speller<'_, 'db>)) -> String {
        let mut to: Speller<'_, 'db> = Speller::new(self, spelling);
        write(&mut to);
        to.out
    }

    /// `core::option::Option<u32>`, `&[u8]`.
    pub fn type_name(&self, ty: Ty<'db>) -> String {
        self.spelled(Spelling::Symbol, |to| to.ty(ty))
    }

    /// What `std::any::type_name` answers.
    pub fn type_name_to_show(&self, ty: Ty<'db>) -> String {
        self.spelled(Spelling::TypeName, |to| to.ty(ty))
    }

    /// `Vec<Row>`, without the crates and modules they are in.
    pub fn short_name(&self, ty: Ty<'db>) -> String {
        cut(&ty.display(self.db, DisplayTarget::from_crate(self.db, self.krate)).to_string())
    }

    /// The same for two types only if they are one, but for lifetimes that no
    /// `for<'a>` in it names: `std::any::TypeId` goes by it.
    pub fn type_identity(&self, ty: Ty<'db>) -> String {
        self.spelled(Spelling::Identity, |to| to.ty(ty))
    }

    pub fn static_name(&self, id: StaticId) -> String {
        self.spelled(Spelling::Symbol, |to| to.static_(id))
    }

    pub fn enum_variant_name(&self, id: EnumVariantId) -> String {
        id.lookup(self.db).name.as_str().to_string()
    }

    pub fn adt_name(&self, id: AdtId) -> String {
        self.spelled(Spelling::Symbol, |to| to.adt(id))
    }

    pub(super) fn short_name_of_adt(&self, id: AdtId) -> &'db str {
        match id {
            AdtId::StructId(id) => StructSignature::of(self.db, id).name.as_str(),
            AdtId::EnumId(id) => EnumSignature::of(self.db, id).name.as_str(),
            AdtId::UnionId(id) => UnionSignature::of(self.db, id).name.as_str(),
        }
    }

    pub(super) fn module_of_adt(&self, id: AdtId) -> ModuleIdLt<'db> {
        match id {
            AdtId::StructId(id) => id.module(self.db),
            AdtId::EnumId(id) => id.module(self.db),
            AdtId::UnionId(id) => id.module(self.db),
        }
    }

    pub fn trait_name(&self, id: TraitId) -> String {
        self.spelled(Spelling::Symbol, |to| to.trait_(id))
    }

    /// The trait with its type arguments, but for `Self`.
    pub fn trait_ref_name(&self, of: TraitRef<'db>) -> String {
        self.spelled(Spelling::Symbol, |to| {
            to.trait_(of.def_id.0);
            to.args(of.args, 1, None, false);
        })
    }

    /// With its version where it is neither the project's own nor Rust's: a
    /// program can have two versions of one crate. `symbols::write_names`
    /// names compiled functions the same way.
    pub fn crate_name(&self, krate: Crate) -> String {
        if let Some(own) = self.live_names.get(&krate) {
            return own.clone();
        }
        let name: String = self.short_crate_name(krate);
        match krate.data(self.db).origin.is_lang() {
            true => name,
            false => format!("{name}@{}", krate.extra_data(self.db).version.as_deref().unwrap_or("?")),
        }
    }

    pub(super) fn short_crate_name(&self, krate: Crate) -> String {
        live_crates::short_name(self.db, krate)
    }

    /// How many type arguments an item takes, with the ones of what it is in.
    pub fn arg_count(&self, id: SolverDefId<'db>) -> usize {
        let all: GenericArgs<'db> = GenericArgs::identity_for_item(self.interner(), id);
        all.as_slice().len()
    }

    pub(super) fn module_name(&self, module: ModuleIdLt<'db>) -> String {
        if let Some(known) = self.names.modules.borrow().get(&module) {
            return known.clone();
        }
        let name: String = match (module.containing_module(self.db), module.name(self.db), module.block(self.db)) {
            (Some(parent), Some(name), _) => format!("{}::{}", self.module_name(parent), name.as_str()),
            (_, _, Some(block)) => self.spelled(Spelling::Symbol, |to| to.block(block)),
            _ => self.crate_name(module.krate(self.db)),
        };
        self.names.modules.borrow_mut().insert(module, name.clone());
        name
    }

    /// The function, or another item with a body, that the block is in.
    pub(super) fn owner_of_block(&self, block: BlockIdLt<'db>) -> Option<DefWithBodyId> {
        // A block in a block is of the same function, which is further out.
        let mut around: Option<ModuleIdLt<'db>> = Some(block.module(self.db));
        while let Some(module) = around.filter(|_| !self.names.block_owners.borrow().contains_key(&block)) {
            self.learn_block_owners(module);
            around = module.block(self.db).map(|block| block.module(self.db));
        }
        self.names.block_owners.borrow().get(&block).copied()
    }

    pub(super) fn places(&self, of: ExpressionStoreOwnerId) -> Rc<Places> {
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
