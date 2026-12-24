//! What the attributes of something say: for what rust-analyzer does not keep.

use std::ops::ControlFlow;

use base_db::Crate;
use cfg::CfgAtom;
use hir_def::expr_store::ExpressionStore;
use hir_def::src::HasSource;
use hir_def::{EnumId, EnumVariantId, FunctionId, ItemContainerId, Lookup, StaticId};
use hir_expand::attrs::{AstKeyValueMetaExt, AstPathExt, expand_cfg_attr};
use hir_ty::db::HirDatabase;
use syntax::ast::{self, HasAttrs, HasName};
use syntax::SmolStr;

use super::{ClosureId, Instance, What, World};

/// `#[inline]`, and what else decides whether a function is copied into those
/// that call it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inlining {
    /// `#[inline(never)]` or `#[cold]`.
    Never,
    Unsaid,
    Asked,
    Always,
}

const INHERITS_OVERFLOW_CHECKS: &str = "rustc_inherit_overflow_checks";

/// What the attributes of a function say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Marked {
    inlining: Inlining,
    is_track_caller: bool,
    asks_for_overflow_checks: bool,
}

/// Kept by rust-analyzer's database, for all threads: to read a function's
/// attributes takes longer than to copy the function.
#[salsa::tracked(returns(copy))]
fn marked(db: &dyn HirDatabase, id: FunctionId) -> Marked {
    let source = id.lookup(db).source(db);
    let mut marked = Marked { inlining: Inlining::Unsaid, is_track_caller: false, asks_for_overflow_checks: false };
    for attribute in source.value.attrs().filter_map(|attr| attr.meta()) {
        let text: String = attribute.to_string().replace(' ', "");
        marked.is_track_caller |= text.contains("track_caller");
        marked.asks_for_overflow_checks |= text.contains(INHERITS_OVERFLOW_CHECKS);
        marked.inlining = match text.as_str() {
            _ if marked.inlining == Inlining::Never => Inlining::Never,
            "inline" => Inlining::Asked,
            "inline(always)" => Inlining::Always,
            "inline(never)" | "cold" | "rustc_no_mir_inline" => Inlining::Never,
            _ => marked.inlining,
        };
    }
    marked
}

impl<'db> World<'db> {
    /// `#[track_caller]`, which rust-analyzer does not keep: read in the
    /// source. An `impl`'s function has it from its trait's too.
    pub fn is_track_caller(&self, id: FunctionId) -> bool {
        if let Some(known) = self.track_caller.borrow().get(&id) {
            return *known;
        }
        let is_it: bool = marked(self.db, id).is_track_caller || self.function_of_trait(id).is_some_and(|of| marked(self.db, of).is_track_caller);
        self.track_caller.borrow_mut().insert(id, is_it);
        is_it
    }

    /// The trait's function that a function of an `impl` stands for.
    fn function_of_trait(&self, id: FunctionId) -> Option<FunctionId> {
        let ItemContainerId::ImplId(within) = id.lookup(self.db).container else { return None };
        let of = self.db.impl_trait(within)?.instantiate_identity().skip_norm_wip().def_id.0;
        of.trait_items(self.db).method_by_name(&hir_def::signatures::FunctionSignature::of(self.db, id).name)
    }

    /// What a function says about being copied into those that call it.
    pub fn inlining(&self, id: FunctionId) -> Inlining {
        if let Some(known) = self.inlining.borrow().get(&id) {
            return *known;
        }
        let found: Inlining = marked(self.db, id).inlining;
        self.inlining.borrow_mut().insert(id, found);
        found
    }

    /// Whether arithmetic in this piece panics when a number grows too large.
    /// As rustc has it: in the crates of a debug build, and there also in the
    /// parts of `core` that ask to be treated like their caller.
    pub fn checks_overflow(&self, instance: &Instance<'db>) -> bool {
        if let Some(known) = self.overflow.borrow().get(instance) {
            return *known;
        }
        let checks: bool = self.finds_overflow_checked(instance);
        self.overflow.borrow_mut().insert(*instance, checks);
        checks
    }

    fn finds_overflow_checked(&self, instance: &Instance<'db>) -> bool {
        let goes_by_caller: bool = match instance.what {
            What::Function(id) => marked(self.db, id).asks_for_overflow_checks,
            What::Closure(id) => self.closure_has_attribute(id, INHERITS_OVERFLOW_CHECKS),
            _ => false,
        };
        match self.crate_of(instance) {
            Some(own) if !goes_by_caller => !own.data(self.db).origin.is_lang() && self.has_debug_assertions(own),
            _ => self.has_debug_assertions(self.krate),
        }
    }

    /// `cfg(debug_assertions)`.
    pub fn has_debug_assertions(&self, krate: Crate) -> bool {
        krate.cfg_options(self.db).check_atom(&CfgAtom::Flag(intern::sym::debug_assertions))
    }

    /// `#[name] |a, b| a + b`.
    fn closure_has_attribute(&self, id: ClosureId<'db>, name: &str) -> bool {
        let of = id.loc(self.db);
        let (_, places) = ExpressionStore::with_source_map(self.db, of.owner.expression_store_owner(self.db));
        let Ok(place) = places.expr_syntax(of.expr) else { return false };
        let node = place.value.to_node(&place.file_id.parse_or_expand(self.db));
        let Some(ast::Expr::ClosureExpr(closure)) = node.left() else { return false };
        closure.attrs().any(|attr| attr.meta().is_some_and(|meta| meta.to_string().contains(name)))
    }

    pub fn is_thread_local(&self, id: StaticId) -> bool {
        let source = id.lookup(self.db).source(self.db);
        source.value.attrs().any(|attr| attr.meta().is_some_and(|meta| meta.to_string() == "thread_local"))
    }

    /// The variant `#[derive(Default)]` takes.
    pub fn default_variant(&self, id: EnumId) -> Option<EnumVariantId> {
        let variants = &id.enum_variants(self.db).variants;
        variants.values().map(|(variant, _)| *variant).find(|variant| {
            let source = variant.lookup(self.db).source(self.db);
            source.value.attrs().any(|attr| attr.meta().is_some_and(|meta| meta.to_string() == "default"))
        })
    }

    /// What the linker calls `item`, a function or a static of an `extern` block
    /// in `krate`.
    ///
    /// Gotcha: a name may be for some systems alone (`cfg_attr`). Without that,
    /// `f32::hypot` asks Windows for `hypotf`, which is `_hypotf` there.
    pub(super) fn link_name(&self, krate: Crate, item: &(impl HasAttrs + HasName)) -> String {
        let given: Option<Option<SmolStr>> = expand_cfg_attr(item.attrs(), || krate.cfg_options(self.db), |meta, _| match meta {
            ast::Meta::KeyValueMeta(meta) if meta.path().is1("link_name") => ControlFlow::Break(meta.value_string()),
            _ => ControlFlow::Continue(()),
        });
        given.flatten().or_else(|| item.name().map(|name| name.text().into())).unwrap_or_default().to_string()
    }
}
