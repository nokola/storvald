//! Where in the source something is: for a panic's message.

use std::cell::RefCell;
use std::sync::Arc;

use base_db::FileId;
use hir_def::src::HasSource;
use hir_def::{AdtId, DefWithBodyId, EnumId, EnumVariantId, ExpressionStoreOwnerId, FunctionId, GenericDefId, Lookup, VariantId};
use hir_expand::{ErasedAstId, FileRange, HirFileId, InFile, MacroCallId, MacroCallKind};
use hir_ty::db::HirDatabase;
use rustc_hash::FxHashMap;
use syntax::ast::AstNode;
use syntax::{SyntaxKind, TextRange, TextSize};

use super::{Instance, World};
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
    starts: RefCell<FxHashMap<ExpressionStoreOwnerId, (FileId, u32)>>,
}

/// The line on which an item of the source started, at the time that code was
/// made of it.
#[derive(Clone, Copy, Debug)]
pub struct StartLine {
    /// The item, or a part of it.
    owner: ExpressionStoreOwnerId,
    pub line: u32,
}

impl StartLine {
    /// On which line the item starts now.
    pub fn now(&self, db: &dyn HirDatabase) -> u32 {
        let (file, start) = start_of(db, self.owner);
        location_in(db, file, start).line
    }
}

/// Turns places of one function into lines, without looking its file up again.
pub struct LineTable {
    lines: Lines,
    owner: ExpressionStoreOwnerId,
    /// Where the function starts.
    start: u32,
}

impl LineTable {
    pub fn start_line(&self) -> StartLine {
        StartLine { owner: self.owner, line: self.line_at(self.start) }
    }

    pub fn file(&self) -> &Arc<str> {
        &self.lines.file
    }

    pub fn line(&self, span: Span) -> u32 {
        self.line_at(self.start.wrapping_add(span.start))
    }

    fn line_at(&self, place: u32) -> u32 {
        self.lines.starts.partition_point(|start| *start <= place) as u32
    }

    pub fn location(&self, span: Span) -> Location {
        let place: u32 = self.start.wrapping_add(span.start);
        let line: u32 = self.line_at(place);
        let start: usize = self.lines.starts[line as usize - 1] as usize;
        // rustc counts characters.
        let column: usize = self.lines.text.get(start..place as usize).map_or(0, |before| before.chars().count());
        Location { file: self.lines.file.clone(), line, column: column as u32 + 1 }
    }
}

/// As `World::location`, for a place counted from the start of a file: reads
/// the text before it.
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

impl<'db> World<'db> {
    /// `None`: no source has the function.
    pub fn line_table(&self, instance: &Instance<'db>) -> Option<LineTable> {
        let owner: ExpressionStoreOwnerId = self.body_id(instance.what)?.expression_store_owner(self.db);
        let known: Option<(FileId, u32)> = self.files.starts.borrow().get(&owner).copied();
        let (file, start) = known.unwrap_or_else(|| start_of(self.db, owner));
        self.files.starts.borrow_mut().insert(owner, (file, start));
        Some(LineTable { lines: self.lines_of(file), owner, start })
    }

    /// Where a panic at `span` says it is.
    pub fn location(&self, instance: &Instance<'db>, span: Span) -> Option<Location> {
        Some(self.line_table(instance)?.location(span))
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
        let own = source.value.syntax().children_with_tokens().find(|part| !matches!(part.kind(), SyntaxKind::ATTR | SyntaxKind::DOC_COMMENT | SyntaxKind::COMMENT | SyntaxKind::WHITESPACE));
        let start: TextSize = own.map_or(source.value.syntax().text_range(), |part| part.text_range()).start();
        let place = InFile::new(source.file_id, TextRange::empty(start)).original_node_file_range_rooted(self.db);
        location_in(self.db, place.file_id.file_id(self.db), place.range.start().into())
    }
}

/// Where the item starts that some code is in: `Span`s count from there.
pub fn start_of(db: &dyn HirDatabase, owner: ExpressionStoreOwnerId) -> (FileId, u32) {
    start_of_item(db, item_of(db, owner))
}

/// rust-analyzer panics about an item that no source has any more.
pub fn start_of_item(db: &dyn HirDatabase, item: ErasedAstId) -> (FileId, u32) {
    let start: TextSize = item.file_id.ast_id_map(db).get_erased(item.value).text_range().start();
    let place: FileRange = written_place(db, item.file_id, start);
    (place.file_id.file_id(db), place.range.start().into())
}

/// The item that some code is in.
fn item_of(db: &dyn HirDatabase, owner: ExpressionStoreOwnerId) -> ErasedAstId {
    let of_adt = |id: AdtId| match id {
        AdtId::StructId(id) => id.lookup(db).id.map(|id| id.erase()),
        AdtId::EnumId(id) => id.lookup(db).id.map(|id| id.erase()),
        AdtId::UnionId(id) => id.lookup(db).id.map(|id| id.erase()),
    };
    let of_enum = |id: EnumVariantId| -> EnumId { id.lookup(db).parent };
    match owner {
        ExpressionStoreOwnerId::Body(DefWithBodyId::FunctionId(id)) => id.lookup(db).id.map(|id| id.erase()),
        ExpressionStoreOwnerId::Body(DefWithBodyId::ConstId(id)) => id.lookup(db).id.map(|id| id.erase()),
        ExpressionStoreOwnerId::Body(DefWithBodyId::StaticId(id)) => id.lookup(db).id.map(|id| id.erase()),
        ExpressionStoreOwnerId::Body(DefWithBodyId::VariantId(id)) => of_adt(of_enum(id).into()),
        ExpressionStoreOwnerId::VariantFields(id) => of_adt(match id {
            VariantId::EnumVariantId(id) => of_enum(id).into(),
            VariantId::StructId(id) => id.into(),
            VariantId::UnionId(id) => id.into(),
        }),
        ExpressionStoreOwnerId::Signature(id) => match id {
            GenericDefId::AdtId(id) => of_adt(id),
            GenericDefId::FunctionId(id) => id.lookup(db).id.map(|id| id.erase()),
            GenericDefId::ImplId(id) => id.lookup(db).id.map(|id| id.erase()),
            GenericDefId::TraitId(id) => id.lookup(db).id.map(|id| id.erase()),
            GenericDefId::TypeAliasId(id) => id.lookup(db).id.map(|id| id.erase()),
            GenericDefId::ConstId(id) => id.lookup(db).id.map(|id| id.erase()),
            GenericDefId::StaticId(id) => id.lookup(db).id.map(|id| id.erase()),
        },
    }
}

/// Where a person wrote what is at `start` in a file. For what a macro wrote:
/// where they called that.
pub(super) fn written_place(db: &dyn HirDatabase, file: HirFileId, start: TextSize) -> FileRange {
    match file {
        HirFileId::FileId(file_id) => FileRange { file_id, range: TextRange::empty(start) },
        HirFileId::MacroFile(call) => {
            let (place, context) = hir_expand::span_for_offset(db, call.expansion_span_map(db), start);
            context.outer_expn(db).map_or(place, |maker| written_at(db, maker.into()))
        }
    }
}

/// Where a person wrote the macro that this one comes from: the call itself, or
/// the outermost one around it. As rustc has it for `line!()` and for the place
/// of a panic.
pub fn written_at(db: &dyn HirDatabase, call: MacroCallId) -> FileRange {
    call_written_at(db, &call.loc(db).kind)
}

pub fn call_written_at(db: &dyn HirDatabase, call: &MacroCallKind) -> FileRange {
    let (file, start) = start_of_call(db, call);
    written_place(db, file, start)
}

pub fn start_of_macro(db: &dyn HirDatabase, call: MacroCallId) -> (HirFileId, TextSize) {
    start_of_call(db, &call.loc(db).kind)
}

fn start_of_call(db: &dyn HirDatabase, call: &MacroCallKind) -> (HirFileId, TextSize) {
    match call {
        MacroCallKind::FnLike { ast_id, .. } => (ast_id.file_id, ast_id.to_ptr(db).text_range().start()),
        kind @ (MacroCallKind::Derive { .. } | MacroCallKind::Attr { .. }) => {
            let place: FileRange = kind.original_call_range_with_input(db);
            (place.file_id.into(), place.range.start())
        }
    }
}
