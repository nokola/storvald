//! What the future of an `async` block holds while it waits.

use std::sync::Arc;

use hir_def::signatures::{StructFlags, StructSignature};
use hir_def::{AdtId, VariantId};
use hir_ty::db::{HirDatabase, InternedCoroutineId};
use hir_ty::next_solver::infer::InferCtxt;
use hir_ty::next_solver::{GenericArgs, ParamEnv, Ty, TyKind};
use hir_ty::traits::structurally_normalize_ty;
use rustc_hash::FxHashSet;
use rustc_type_ir::TypeVisitableExt as _;
use rustc_type_ir::inherent::{GenericArgs as _, IntoKind};

use super::layout_query::NoLayout;
use super::{BodyKey, World};
use crate::build::build;
use crate::refusal::Refusal;
use crate::steps::Kept;

pub type CoroutineId<'db> = InternedCoroutineId<'db>;

/// The locals that the block's future keeps. Kept by rust-analyzer's database:
/// an edit that leaves them as they are changes no layout.
#[salsa::tracked(returns(clone))]
pub fn kept_of<'db>(db: &'db dyn HirDatabase, id: InternedCoroutineId<'db>) -> Result<Arc<Kept>, NoLayout> {
    let built = build(db, BodyKey::Coroutine(id)).map_err(|why| NoLayout { what: format!("its `async` block has {why}"), is_mistake: why.is_mistake })?;
    let coroutine = built.coroutine.ok_or_else(|| NoLayout::new("it is no `async` block"))?;
    Ok(Arc::new(coroutine.kept))
}

/// Whether a value of this type has the future of an `async` block in it.
///
/// Needed because rust-analyzer says that such a future needs no drop when
/// nothing that it captured does. It may still keep a local that does.
pub fn holds_future<'db>(infcx: &InferCtxt<'db>, env: ParamEnv<'db>, ty: Ty<'db>) -> bool {
    // No type has one in it without naming it.
    ty.has_coroutines() && has_future(infcx, env, ty, &mut FxHashSet::default())
}

fn has_future<'db>(infcx: &InferCtxt<'db>, env: ParamEnv<'db>, ty: Ty<'db>, seen: &mut FxHashSet<Ty<'db>>) -> bool {
    let ty: Ty<'db> = structurally_normalize_ty(infcx, ty, env);
    if !ty.has_coroutines() || !seen.insert(ty) {
        return false;
    }
    let db = infcx.interner.db;
    let mut has = |ty: Ty<'db>| has_future(infcx, env, ty, seen);
    match ty.kind() {
        TyKind::Coroutine(..) => true,
        TyKind::Tuple(items) => items.iter().any(has),
        TyKind::Array(item, _) | TyKind::Slice(item) => has(item),
        TyKind::Closure(_, args) => has(args.as_closure().tupled_upvars_ty()),
        TyKind::Adt(def, args) => {
            let variants: Vec<VariantId> = match def.def_id() {
                // Nothing drops what these hold.
                AdtId::StructId(id) if StructSignature::of(db, id).flags.intersects(StructFlags::IS_MANUALLY_DROP | StructFlags::IS_PHANTOM_DATA) => return false,
                AdtId::UnionId(_) => return false,
                AdtId::StructId(id) => vec![id.into()],
                AdtId::EnumId(id) => id.enum_variants(db).variants.values().map(|&(variant, _)| variant.into()).collect(),
            };
            let mut fields = variants.into_iter().flat_map(|variant| db.field_types(variant).iter());
            fields.any(|(_, field)| has(field.ty().instantiate(infcx.interner, args).skip_norm_wip()))
        }
        _ => false,
    }
}

impl<'db> World<'db> {
    /// The types of the locals that the future of `ty`, an `async` block's
    /// type, keeps.
    pub fn kept_types(&self, id: CoroutineId<'db>, args: GenericArgs<'db>) -> Result<Vec<Ty<'db>>, Refusal> {
        let kept: Arc<Kept> = kept_of(self.db, id).map_err(|why| Refusal { is_mistake: why.is_mistake, ..Refusal::anywhere(why.what) })?;
        kept.types.iter().map(|ty| self.fill(ty.as_ref(), args)).collect()
    }
}
