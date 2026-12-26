//! Whether anybody notices that a value was not dropped.
//!
//! Needed for a panic in live code: what a function holds is dropped then only
//! where that matters. A `MutexGuard` has to open its lock; a `Vec` of numbers
//! is left where it is, which costs its memory and saves code and time in each
//! function that has one.

use hir_def::signatures::{EnumSignature, StructFlags, StructSignature};
use hir_def::{AdtId, HasModule, VariantId};
use hir_ty::next_solver::infer::InferCtxt;
use hir_ty::next_solver::{ParamEnv, Ty, TyKind};
use hir_ty::traits::structurally_normalize_ty;
use rustc_hash::FxHashSet;
use rustc_type_ir::inherent::{GenericArgs as _, IntoKind};

use super::World;
use super::inside::Inside;

/// Types whose own `Drop` only gives memory back, and drops what is in it: by
/// crate and name.
const HOLDS_MEMORY: [(&str, &str); 16] = [
    ("core", "IntoIter"),
    ("core", "PolymorphicIter"),
    ("alloc", "Box"),
    ("alloc", "Vec"),
    ("alloc", "RawVec"),
    ("alloc", "VecDeque"),
    ("alloc", "LinkedList"),
    ("alloc", "BTreeMap"),
    ("alloc", "IntoIter"),
    ("alloc", "CString"),
    ("hashbrown", "RawTable"),
    ("hashbrown", "RawTableInner"),
    ("hashbrown", "HashMap"),
    ("hashbrown", "HashSet"),
    ("hashbrown", "HashTable"),
    ("hashbrown", "RawIntoIter"),
];

/// No program needs more in one type.
const MOST_TYPES: usize = 1000;

/// Whether something else can tell that a value of this type was not dropped.
/// `true` where that is not known: `dyn`, a type parameter, an `async` block.
///
/// Also returns the project's types that decide it.
pub fn has_effect_when_dropped<'db>(infcx: &InferCtxt<'db>, env: ParamEnv<'db>, ty: Ty<'db>) -> (bool, Inside) {
    let mut seen: FxHashSet<Ty<'db>> = FxHashSet::default();
    let has: bool = has_effect(infcx, env, ty, &mut seen);
    let db = infcx.interner.db;
    let types = seen.into_iter().filter_map(|ty| ty.as_adt()).map(|(id, _)| id);
    (has, types.filter(|id| id.krate(db).data(db).origin.is_local()).collect())
}

/// `seen`: types met so far. One that is in itself adds nothing.
fn has_effect<'db>(infcx: &InferCtxt<'db>, env: ParamEnv<'db>, ty: Ty<'db>, seen: &mut FxHashSet<Ty<'db>>) -> bool {
    let ty: Ty<'db> = structurally_normalize_ty(infcx, ty, env);
    if !seen.insert(ty) {
        return false;
    }
    // `struct Grows<T>(Option<Box<Grows<(T, T)>>>)`: each has another one in it.
    if seen.len() > MOST_TYPES {
        return true;
    }
    let db = infcx.interner.db;
    let mut has = |ty: Ty<'db>| has_effect(infcx, env, ty, seen);
    match ty.kind() {
        TyKind::Bool | TyKind::Char | TyKind::Int(_) | TyKind::Uint(_) | TyKind::Float(_) | TyKind::Str | TyKind::Never => false,
        TyKind::RawPtr(..) | TyKind::Ref(..) | TyKind::FnDef(..) | TyKind::FnPtr(..) | TyKind::Foreign(_) => false,
        TyKind::Tuple(items) => items.iter().any(has),
        // A pattern type: the address in a `NonNull`.
        TyKind::Array(item, _) | TyKind::Slice(item) | TyKind::Pat(item, _) => has(item),
        TyKind::Closure(_, args) => has(args.as_closure().tupled_upvars_ty()),
        TyKind::Adt(adt, args) => {
            let variants: Vec<VariantId> = match adt.def_id() {
                // Nothing drops what these hold.
                AdtId::StructId(id) if StructSignature::of(db, id).flags.intersects(StructFlags::IS_MANUALLY_DROP | StructFlags::IS_PHANTOM_DATA) => return false,
                AdtId::UnionId(_) => return db.destructor(adt.def_id()).is_some(),
                AdtId::StructId(id) => vec![id.into()],
                AdtId::EnumId(id) => id.enum_variants(db).variants.values().map(|&(variant, _)| variant.into()).collect(),
            };
            if db.destructor(adt.def_id()).is_some() {
                return !holds_memory(infcx, adt.def_id()) || args.types().any(has);
            }
            let mut fields = variants.into_iter().flat_map(|variant| db.field_types(variant).iter());
            fields.any(|(_, field)| has(field.ty().instantiate(infcx.interner, args).skip_norm_wip()))
        }
        _ => true,
    }
}

fn holds_memory(infcx: &InferCtxt<'_>, id: AdtId) -> bool {
    let db = infcx.interner.db;
    let name: &str = match id {
        AdtId::StructId(id) => StructSignature::of(db, id).name.as_str(),
        AdtId::EnumId(id) => EnumSignature::of(db, id).name.as_str(),
        AdtId::UnionId(_) => return false,
    };
    let is_of = |krate: &str| id.krate(db).extra_data(db).display_name.as_ref().is_some_and(|it| it.crate_name().symbol().as_str() == krate);
    HOLDS_MEMORY.iter().any(|(krate, holder)| *holder == name && is_of(krate))
}

impl<'db> World<'db> {
    pub fn has_effect_when_dropped(&self, ty: Ty<'db>) -> bool {
        let mut effects = self.effects.borrow_mut();
        let (has, inside) = effects.entry(ty).or_insert_with(|| has_effect_when_dropped(&self.infcx, self.env.param_env, ty));
        self.note_all(inside);
        *has
    }
}
