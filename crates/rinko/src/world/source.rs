//! Where in the source something is, and what its attributes say: for a
//! panic's message, and for what rust-analyzer does not keep.

use std::cell::RefCell;
use std::ops::ControlFlow;
use std::sync::Arc;

use base_db::{Crate, FileId};
use cfg::CfgAtom;
use hir_def::expr_store::ExpressionStore;
use hir_def::src::HasSource;
use hir_def::{AdtId, DefWithBodyId, EnumId, EnumVariantId, ExpressionStoreOwnerId, FunctionId, GenericDefId, ItemContainerId, Lookup, StaticId, VariantId};
use hir_expand::attrs::{AstKeyValueMetaExt, AstPathExt, expand_cfg_attr};
use hir_expand::{HirFileId, InFile};
use hir_ty::InferBodyId;
use hir_ty::db::HirDatabase;
use rustc_hash::FxHashMap;
use syntax::ast::{self, AstNode, HasAttrs, HasName};
use syntax::{SmolStr, SyntaxKind, TextRange, TextSize};

use super::{ClosureId, Instance, What, World};
use crate::steps::Span;

/// A place in the source as a person reads it. Lines and columns count from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Location {
    pub file: Arc<str>,
    pub line: u32,
    pub column: u32,
}

/// A file's path, its text, and where each of its lines starts.
#[derive(Clone)]
struct Lines {
    file: Arc<str>,
    text: Arc<str>,
    starts: Arc<[u32]>,
}

#[derive(Default)]
pub(super) struct Files {
    lines: RefCell<FxHashMap<FileId, Lines>>,
    file_of: RefCell<FxHashMap<ExpressionStoreOwnerId, FileId>>,
}

/// Turns places of one function into lines, without looking its file up again.
pub struct LineTable {
    lines: Lines,
}

impl LineTable {
    pub fn file(&self) -> &Arc<str> {
        &self.lines.file
    }

    pub fn line(&self, span: Span) -> u32 {
        self.lines.starts.partition_point(|start| *start <= span.start) as u32
    }

    pub fn location(&self, span: Span) -> Location {
        let line: u32 = self.line(span);
        let start: usize = self.lines.starts[line as usize - 1] as usize;
        // rustc counts characters.
        let column: usize = self.lines.text.get(start..span.start as usize).map_or(0, |before| before.chars().count());
        Location { file: self.lines.file.clone(), line, column: column as u32 + 1 }
    }
}

/// As `World::location`, for one place in a file: reads the text before it.
pub fn location_in(db: &dyn HirDatabase, file: FileId, start: u32) -> Location {
    let text: &str = db.file_text(file).text(db);
    let before: &str = text.get(..start as usize).unwrap_or_default();
    let line: usize = before.bytes().filter(|&byte| byte == b'\n').count() + 1;
    let column: usize = before.rsplit('\n').next().map_or(0, |before| before.chars().count()) + 1;
    Location { file: path_of(db, file), line: line as u32, column: column as u32 }
}

fn path_of(db: &dyn HirDatabase, file: FileId) -> Arc<str> {
    let root = db.source_root(db.file_source_root(file).source_root_id(db)).source_root(db);
    Arc::from(root.path_for_file(&file).map(|path| path.to_string()).unwrap_or_default())
}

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

impl<'db> World<'db> {
    /// `None`: no source has the function.
    pub fn line_table(&self, instance: &Instance<'db>) -> Option<LineTable> {
        let owner: ExpressionStoreOwnerId = match self.body_id(instance.what)? {
            InferBodyId::DefWithBodyId(id) => ExpressionStoreOwnerId::Body(id),
            InferBodyId::AnonConstId(id) => id.loc(self.db).owner,
        };
        let known: Option<FileId> = self.files.file_of.borrow().get(&owner).copied();
        let file: FileId = known.unwrap_or_else(|| self.file_of(owner).original_file(self.db).file_id(self.db));
        self.files.file_of.borrow_mut().insert(owner, file);
        Some(LineTable { lines: self.lines_of(file) })
    }

    /// Where a panic at `span` says it is.
    pub fn location(&self, instance: &Instance<'db>, span: Span) -> Option<Location> {
        Some(self.line_table(instance)?.location(span))
    }

    fn file_of(&self, owner: ExpressionStoreOwnerId) -> HirFileId {
        let db = self.db;
        let of_adt = |id: AdtId| match id {
            AdtId::StructId(id) => id.lookup(db).id.file_id,
            AdtId::EnumId(id) => id.lookup(db).id.file_id,
            AdtId::UnionId(id) => id.lookup(db).id.file_id,
        };
        let of_enum = |id: EnumVariantId| -> EnumId { id.lookup(db).parent };
        match owner {
            ExpressionStoreOwnerId::Body(DefWithBodyId::FunctionId(id)) => id.lookup(db).id.file_id,
            ExpressionStoreOwnerId::Body(DefWithBodyId::ConstId(id)) => id.lookup(db).id.file_id,
            ExpressionStoreOwnerId::Body(DefWithBodyId::StaticId(id)) => id.lookup(db).id.file_id,
            ExpressionStoreOwnerId::Body(DefWithBodyId::VariantId(id)) => of_adt(of_enum(id).into()),
            ExpressionStoreOwnerId::VariantFields(id) => of_adt(match id {
                VariantId::EnumVariantId(id) => of_enum(id).into(),
                VariantId::StructId(id) => id.into(),
                VariantId::UnionId(id) => id.into(),
            }),
            ExpressionStoreOwnerId::Signature(id) => match id {
                GenericDefId::AdtId(id) => of_adt(id),
                GenericDefId::FunctionId(id) => id.lookup(db).id.file_id,
                GenericDefId::ImplId(id) => id.lookup(db).id.file_id,
                GenericDefId::TraitId(id) => id.lookup(db).id.file_id,
                GenericDefId::TypeAliasId(id) => id.lookup(db).id.file_id,
                GenericDefId::ConstId(id) => id.lookup(db).id.file_id,
                GenericDefId::StaticId(id) => id.lookup(db).id.file_id,
            },
        }
    }

    fn lines_of(&self, file: FileId) -> Lines {
        if let Some(known) = self.files.lines.borrow().get(&file) {
            return known.clone();
        }
        let text: Arc<str> = Arc::from(&**self.db.file_text(file).text(self.db));
        let starts: Arc<[u32]> = std::iter::once(0).chain(text.bytes().zip(1u32..).filter(|(byte, _)| *byte == b'\n').map(|(_, next)| next)).collect();
        let found = Lines { file: path_of(self.db, file), text, starts };
        self.files.lines.borrow_mut().insert(file, found.clone());
        found
    }

    /// Where the function starts, after its attributes.
    pub fn location_of_function(&self, id: FunctionId) -> Location {
        let source = id.lookup(self.db).source(self.db);
        let own = source.value.syntax().children_with_tokens().find(|part| !matches!(part.kind(), SyntaxKind::ATTR | SyntaxKind::COMMENT | SyntaxKind::WHITESPACE));
        let start: TextSize = own.map_or(source.value.syntax().text_range(), |part| part.text_range()).start();
        let place = InFile::new(source.file_id, TextRange::empty(start)).original_node_file_range_rooted(self.db);
        location_in(self.db, place.file_id.file_id(self.db), place.range.start().into())
    }

    /// `#[track_caller]`, which rust-analyzer does not keep: read in the
    /// source. An `impl`'s function has it from its trait's too.
    pub fn is_track_caller(&self, id: FunctionId) -> bool {
        if let Some(known) = self.track_caller.borrow().get(&id) {
            return *known;
        }
        let is_it: bool = self.has_attribute(id, "track_caller") || self.function_of_trait(id).is_some_and(|of| self.has_attribute(of, "track_caller"));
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
        let source = id.lookup(self.db).source(self.db);
        let mut found: Inlining = Inlining::Unsaid;
        for attribute in source.value.attrs().filter_map(|attr| attr.meta()) {
            let text: String = attribute.to_string().replace(' ', "");
            found = match text.as_str() {
                "inline" => Inlining::Asked,
                "inline(always)" => Inlining::Always,
                "inline(never)" | "cold" | "rustc_no_mir_inline" => {
                    found = Inlining::Never;
                    break;
                }
                _ => found,
            };
        }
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
        const ASKS: &str = "rustc_inherit_overflow_checks";
        let goes_by_caller: bool = match instance.what {
            What::Function(id) => self.has_attribute(id, ASKS),
            What::Closure(id) => self.closure_has_attribute(id, ASKS),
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

    pub(super) fn has_attribute(&self, id: FunctionId, name: &str) -> bool {
        let source = id.lookup(self.db).source(self.db);
        source.value.attrs().any(|attr| attr.meta().is_some_and(|meta| meta.to_string().contains(name)))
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
