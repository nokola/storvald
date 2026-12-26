//! Where rust-analyzer has what is in a file.

use base_db::Crate;
use hir_def::include_macro_invoc;
use hir_def::nameres::crate_def_map;
use hir_expand::{ErasedAstId, HirFileId, InFile};
use ide_db::RootDatabase;
use span::{AstIdMap, AstIdNode, ErasedFileAstId};
use syntax::ast::{self, AstNode, HasAttrs, HasName};
use syntax::{AstPtr, SourceFile, SyntaxKind, SyntaxNode};
use vfs::FileId;

use super::super::change::{self, Block};
use super::super::sources::parsed_in_program;
use crate::world::Read;

/// Where rust-analyzer has what is in a file.
pub struct Places<'db> {
    semantics: hir::Semantics<'db, RootDatabase>,
    /// `parsed_in_program`
    pub tree: SourceFile,
    /// The one that `semantics` knows.
    known_tree: SourceFile,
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
        Places { tree: parsed_in_program(db, live, id), known_tree: semantics.parse_guess_edition(id), ids: own.ast_id_map(db), semantics, files }
    }

    fn known<N: AstNode>(&self, item: &N) -> N {
        AstPtr::new(item).to_node(self.known_tree.syntax())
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
        if let Block::Impl(of) = of { self.functions_of_trait(&self.known(of)) } else { None }
    }

    fn functions_of_trait(&self, of: &ast::Impl) -> Option<Vec<String>> {
        let of: hir::Trait = self.semantics.to_impl_def(of)?.trait_(self.semantics.db)?;
        Some(functions_of(self.semantics.db, of))
    }

    /// All functions of the traits that a type has by macros in its `#[derive]`s.
    /// `None`: they give it more than traits.
    ///
    /// The code itself has to do with the type (`written_for`).
    pub(super) fn names_by_macros(&self, ty: &ast::Adt) -> Option<Vec<String>> {
        let mut names: Vec<String> = Vec::new();
        let metas = self.known(ty).attrs().filter(|attr| attr.simple_name().is_some_and(|name| name == "derive")).filter_map(|attr| attr.meta());
        for written in metas.filter_map(|meta| self.semantics.expand_derive_macro(&meta)).flatten().flatten() {
            let is_part_of_other = |item: &ast::Item| item.syntax().ancestors().skip(1).any(|around| matches!(around.kind(), SyntaxKind::FN | SyntaxKind::IMPL));
            for item in written.value.descendants().filter_map(ast::Item::cast).filter(|item| !is_part_of_other(item)) {
                match item {
                    ast::Item::Impl(of) if of.trait_().is_some() => names.extend(self.functions_of_trait(&of)?),
                    // `const _: () = { impl … }`
                    ast::Item::Const(of) if of.name().is_none() => {}
                    ast::Item::Use(_) | ast::Item::ExternCrate(_) => {}
                    _ => return None,
                }
            }
        }
        Some(names)
    }

    /// Whether an attribute of the type is a macro, and none of a `#[derive]`.
    pub(super) fn has_macro(&self, ty: &ast::Adt) -> bool {
        self.files.iter().any(|file| match file {
            HirFileId::FileId(_) => self.semantics.expand_attr_macro(&ast::Item::from(self.known(ty))).is_some(),
            // rust-analyzer tells it of modules alone.
            HirFileId::MacroFile(_) => change::has_macro(ty.syntax()),
        })
    }
}

/// The names of all functions of a trait.
pub(super) fn functions_of(db: &RootDatabase, of: hir::Trait) -> Vec<String> {
    let functions = of.items(db).into_iter().filter_map(|item| if let hir::AssocItem::Function(one) = item { Some(one) } else { None });
    functions.map(|one| one.name(db).as_str().to_string()).collect()
}
