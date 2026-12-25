//! The table behind a `dyn` pointer: which function is at which place.
//!
//! Follows `rustc_trait_selection::traits::vtable` (MIT or Apache-2.0), so
//! that compiled code can call through a table Rinko made and the other way
//! round.

use hir_def::signatures::{FnFlags, FunctionSignature};
use hir_def::src::HasSource as _;
use hir_def::{AssocItemId, FunctionId, GenericDefId, ItemContainerId, Lookup, TraitId};
use hir_ty::next_solver::{ClauseKind, GenericArgs, Predicate, SolverDefId, TraitRef, Ty, TyKind};
use rustc_hash::FxHashSet;
use rustc_type_ir::inherent::{BoundExistentialPredicates as _, IntoKind};
use rustc_type_ir::Interner as _;
use syntax::SyntaxNode;
use syntax::ast::{AstNode as _, HasName as _, HasTypeBounds as _};

use super::{Resolved, World};
use crate::refusal::Refusal;

/// See `World::live_tables`.
pub type TableShape = Vec<String>;

#[derive(Clone, Debug)]
pub enum TableEntry<'db> {
    /// The function that drops the value. 0 when there is nothing to do.
    Drop,
    Size,
    Align,
    Function(Resolved<'db>),
    /// A function this type can't have: never called.
    Empty,
    /// The table of a supertrait, for `dyn Sub` as `dyn Super`.
    Super(TraitRef<'db>),
}

/// How many entries come before the first function.
const BEFORE_FUNCTIONS: usize = 3;

/// A part of a table: a trait's own functions, then perhaps that trait's own
/// table.
struct Segment<'db> {
    of: TraitRef<'db>,
    has_super_entry: bool,
}

impl<'db> World<'db> {
    /// The table of `ty` as `dyn Trait`. `None` for the trait: a `dyn Send`,
    /// which has no functions.
    pub fn table(&self, ty: Ty<'db>, of: Option<TraitRef<'db>>) -> Result<Vec<TableEntry<'db>>, Refusal> {
        let mut entries: Vec<TableEntry<'db>> = vec![TableEntry::Drop, TableEntry::Size, TableEntry::Align];
        let Some(of) = of else { return Ok(entries) };
        let of: TraitRef<'db> = of.with_replaced_self_ty(self.interner(), ty);
        for segment in self.segments(of)? {
            for id in self.table_functions(segment.of.def_id.0) {
                let args: GenericArgs<'db> = self.args_of_method(segment.of, id);
                entries.push(match self.can_be_called(id, args) {
                    true => TableEntry::Function(self.resolve_for_table(id, args)?),
                    false => TableEntry::Empty,
                });
            }
            if segment.has_super_entry {
                entries.push(TableEntry::Super(segment.of));
            }
        }
        Ok(entries)
    }

    /// Where the trait's function is in the table of a `dyn` type. `None`: it
    /// is not called through the table.
    pub fn table_index(&self, dyn_ty: Ty<'db>, id: FunctionId, args: GenericArgs<'db>) -> Result<Option<usize>, Refusal> {
        let ItemContainerId::TraitId(wanted) = id.lookup(self.db).container else { return Ok(None) };
        let Some(of) = self.principal(dyn_ty) else { return Ok(None) };
        let mut index: usize = BEFORE_FUNCTIONS;
        for segment in self.segments(of)? {
            let functions: Vec<FunctionId> = self.table_functions(segment.of.def_id.0);
            let is_this: bool = segment.of.def_id.0 == wanted && segment.of.args.as_slice() == &args.as_slice()[..segment.of.args.as_slice().len()];
            if is_this && let Some(at) = functions.iter().position(|one| *one == id) {
                return Ok(Some(index + at));
            }
            index += functions.len() + usize::from(segment.has_super_entry);
        }
        Ok(None)
    }

    /// What decides about the tables of the project's own traits, as far as this
    /// `World` has to do with them: by the trait's name, its supertraits and what
    /// each function in the table is called, takes and returns.
    pub fn live_tables(&self) -> Vec<(String, TableShape)> {
        self.traits_with_table().into_iter().map(|id| (self.trait_name(id), self.table_shape(id))).collect()
    }

    fn table_shape(&self, id: TraitId) -> TableShape {
        let text = |node: &dyn Fn() -> Option<SyntaxNode>| node().map(|node| node.text().to_string()).unwrap_or_default();
        let of_trait = id.lookup(self.db).source(self.db).value;
        let functions = self.table_functions(id).into_iter().map(|id| {
            let function = id.lookup(self.db).source(self.db).value;
            let takes = function.param_list().into_iter().flat_map(|list| {
                let types = list.params().filter_map(|param| Some(param.ty()?.syntax().text().to_string()));
                list.self_param().map(|param| param.syntax().text().to_string()).into_iter().chain(types).collect::<Vec<String>>()
            });
            format!("{}({}) {}", function.name().map(|name| name.to_string()).unwrap_or_default(), takes.collect::<Vec<String>>().join(", "), text(&|| Some(function.ret_type()?.syntax().clone())))
        });
        std::iter::once(text(&|| Some(of_trait.type_bound_list()?.syntax().clone()))).chain(functions).collect()
    }

    /// Whether a function of one of these traits is in the table of this `dyn`
    /// type.
    pub fn has_table_of(&self, dyn_ty: Ty<'db>, traits: &[String]) -> bool {
        let Some(of) = self.principal(dyn_ty) else { return false };
        !traits.is_empty() && hir_ty::all_super_traits(self.db, of.def_id.0).iter().any(|id| traits.contains(&self.trait_name(*id)))
    }

    /// Where the table of a supertrait is in the table of `dyn_ty`. `None`:
    /// both tables start alike, the same pointer does for both.
    pub fn super_table_index(&self, dyn_ty: Ty<'db>, wanted: TraitRef<'db>) -> Result<Option<usize>, Refusal> {
        let Some(of) = self.principal(dyn_ty) else { return Ok(None) };
        let mut index: usize = BEFORE_FUNCTIONS;
        for segment in self.segments(of)? {
            index += self.table_functions(segment.of.def_id.0).len();
            if segment.of.def_id == wanted.def_id && segment.of.args.as_slice()[1..] == wanted.args.as_slice()[1..] {
                return Ok(segment.has_super_entry.then_some(index));
            }
            index += usize::from(segment.has_super_entry);
        }
        Ok(None)
    }

    /// The trait of a `dyn` type, with the type itself as `Self`.
    pub fn principal(&self, dyn_ty: Ty<'db>) -> Option<TraitRef<'db>> {
        let TyKind::Dynamic(bounds, _) = dyn_ty.kind() else { return None };
        let of = bounds.principal()?.with_self_ty(self.interner(), dyn_ty).skip_binder();
        self.fill(of, GenericArgs::empty()).ok()
    }

    /// The parts of a trait's table in their order: a trait's first supertrait
    /// comes before its own functions, so a table of the trait starts as a
    /// table of that supertrait does.
    fn segments(&self, of: TraitRef<'db>) -> Result<Vec<Segment<'db>>, Refusal> {
        self.note_table(of.def_id.0);
        let mut found: Vec<Segment<'db>> = Vec::new();
        let mut visited: FxHashSet<TraitRef<'db>> = FxHashSet::default();
        visited.insert(of);
        let mut is_past_first: bool = false;
        self.add_segments(of, false, &mut visited, &mut is_past_first, &mut found)?;
        Ok(found)
    }

    fn add_segments(&self, of: TraitRef<'db>, has_super_entry: bool, visited: &mut FxHashSet<TraitRef<'db>>, is_past_first: &mut bool, found: &mut Vec<Segment<'db>>) -> Result<(), Refusal> {
        for one in self.direct_supertraits(of)? {
            if visited.insert(one) {
                let has_super_entry: bool = *is_past_first;
                self.add_segments(one, has_super_entry, visited, is_past_first, found)?;
            }
        }
        let has_functions: bool = self.has_table_functions(of.def_id.0);
        found.push(Segment { of, has_super_entry: has_super_entry && has_functions });
        *is_past_first |= has_functions;
        Ok(())
    }

    fn direct_supertraits(&self, of: TraitRef<'db>) -> Result<Vec<TraitRef<'db>>, Refusal> {
        let interner = self.interner();
        let clauses = interner.explicit_super_predicates_of(of.def_id).iter_identity();
        let mut found: Vec<TraitRef<'db>> = Vec::new();
        for (clause, _) in clauses.into_iter().map(|it| it.skip_norm_wip()) {
            if let ClauseKind::Trait(one) = clause.kind().skip_binder()
                && one.trait_ref.self_ty().is_param(0)
            {
                found.push(self.fill(one.trait_ref, of.args)?);
            }
        }
        Ok(found)
    }

    fn has_table_functions(&self, id: TraitId) -> bool {
        !self.table_functions(id).is_empty() || hir_ty::all_super_traits(self.db, id).iter().any(|one| *one != id && !self.table_functions(*one).is_empty())
    }

    /// A trait's own functions that a `dyn` value can be asked for, in the
    /// order of the source.
    fn table_functions(&self, id: TraitId) -> Vec<FunctionId> {
        id.trait_items(self.db)
            .items
            .iter()
            .filter_map(|(_, item)| match item {
                AssocItemId::FunctionId(id) => Some(*id),
                _ => None,
            })
            .filter(|id| {
                let def: GenericDefId = (*id).into();
                let own = hir_def::hir::generics::GenericParams::of(self.db, def);
                FunctionSignature::of(self.db, *id).flags.contains(FnFlags::HAS_SELF_PARAM) && own.len_type_or_consts() == 0 && !self.db.generics_require_sized_self(def)
            })
            .collect()
    }

    fn args_of_method(&self, of: TraitRef<'db>, id: FunctionId) -> GenericArgs<'db> {
        let own: usize = self.arg_count(SolverDefId::FunctionId(id)).saturating_sub(of.args.as_slice().len());
        let erased = hir_ty::next_solver::Region::new_erased(self.interner());
        GenericArgs::new_from_iter(of.args.as_slice().iter().copied().chain((0..own).map(|_| erased.into())))
    }

    /// Whether the function's `where` lines hold for the type.
    fn can_be_called(&self, id: FunctionId, args: GenericArgs<'db>) -> bool {
        let interner = self.interner();
        let predicates = interner.own_predicates_of(SolverDefId::FunctionId(id)).iter_instantiated(interner, args);
        predicates.into_iter().all(|clause| {
            let Ok(clause) = self.fill(clause.skip_norm_wip(), args) else { return false };
            let obligation = hir_ty::next_solver::infer::traits::Obligation::new(interner, hir_ty::next_solver::infer::traits::ObligationCause::dummy(), self.env.param_env, <hir_ty::next_solver::Clause<'db> as rustc_type_ir::Upcast<_, Predicate<'db>>>::upcast(clause, interner));
            self.infcx().predicate_must_hold_modulo_regions(&obligation)
        })
    }
}
