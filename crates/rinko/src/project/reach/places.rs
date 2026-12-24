//! Where rust-analyzer has what is in a file.

use base_db::Crate;
use hir_def::include_macro_invoc;
use hir_def::nameres::crate_def_map;
use hir_expand::{ErasedAstId, HirFileId, InFile};
use ide_db::RootDatabase;
use span::{AstIdMap, AstIdNode, ErasedFileAstId};
use syntax::ast::{self, AstNode};
use syntax::{SourceFile, SyntaxNode};
use vfs::FileId;

use super::super::change::{self, Block};
use crate::world::Read;

/// Where rust-analyzer has what is in a file.
pub struct Places<'db> {
    semantics: hir::Semantics<'db, RootDatabase>,
    pub tree: SourceFile,
    ids: &'db AstIdMap,
    /// The file itself, if it is a module, and the macro call of each `include!`
    /// of it. Empty when no code is made of it.
    pub(super) files: Vec<HirFileId>,
}

impl<'db> Places<'db> {
    /// `live`: the project's crates.
    pub fn of(db: &'db RootDatabase, live: &[Crate], id: FileId) -> Places<'db> {
        let semantics = hir::Semantics::new(db);
        let own: HirFileId = semantics.attach_first_edition(id).into();
        let is_module: bool = live.iter().any(|krate| crate_def_map(db, *krate).modules_for_file(db, id).next().is_some());
        let mut files: Vec<HirFileId> = if is_module { vec![own] } else { Vec::new() };
        for krate in live {
            for (call, file) in include_macro_invoc(db, *krate).values().flatten() {
                if file.file_id(db) == id && !files.contains(&(*call).into()) {
                    files.push((*call).into());
                }
            }
        }
        Places { tree: semantics.parse_guess_edition(id), ids: own.ast_id_map(db), semantics, files }
    }

    pub fn is_code(&self) -> bool {
        !self.files.is_empty()
    }

    pub fn all<'a>(&'a self, item: &impl AstIdNode) -> impl Iterator<Item = ErasedAstId> + 'a {
        let id: ErasedFileAstId = self.ids.ast_id(item).erase();
        self.files.iter().map(move |file| InFile::new(*file, id))
    }

    /// All that is declared inside of a function, a constant or a static, which
    /// nothing else can have to do with.
    pub(super) fn inside<'a>(&'a self, item: &SyntaxNode) -> impl Iterator<Item = Read> + 'a {
        let items: Vec<ast::Item> = item.descendants().skip(1).filter_map(ast::Item::cast).collect();
        items.into_iter().flat_map(|item| {
            let reads: &[fn(ErasedAstId) -> Read] = match item {
                ast::Item::Fn(_) => &[Read::Body, Read::Head],
                ast::Item::Const(_) | ast::Item::Static(_) => &[Read::Value],
                _ => &[],
            };
            let places: Vec<ErasedAstId> = self.all(&item).collect();
            places.into_iter().flat_map(|place| reads.iter().map(move |read| read(place)))
        })
    }

    /// All functions of the trait that an `impl` is of. `None`: rust-analyzer
    /// does not know it.
    pub(super) fn names_in_trait(&self, of: &Block) -> Option<Vec<String>> {
        let Block::Impl(of) = of else { return None };
        let of: hir::Trait = self.semantics.to_impl_def(of)?.trait_(self.semantics.db)?;
        let functions = of.items(self.semantics.db).into_iter().filter_map(|item| if let hir::AssocItem::Function(one) = item { Some(one) } else { None });
        Some(functions.map(|one| one.name(self.semantics.db).as_str().to_string()).collect())
    }

    /// Whether an attribute of the type is a macro.
    pub(super) fn has_macro(&self, ty: &ast::Adt) -> bool {
        self.files.iter().any(|file| match file {
            HirFileId::FileId(_) => self.semantics.expand_attr_macro(&ast::Item::from(ty.clone())).is_some(),
            // rust-analyzer tells it of modules alone.
            HirFileId::MacroFile(_) => change::has_macro(ty.syntax()),
        })
    }
}
