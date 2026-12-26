//! Which function a name in the source stands for.

use hir::{Adt, AsAssocItem, AssocItemContainer, Function, ModuleDef, PathResolution, Semantics};
use hir_expand::ErasedAstId;
use ide_db::RootDatabase;
use syntax::ast::{self, AstNode};
use syntax::{SourceFile, SyntaxKind, SyntaxNode, SyntaxToken};
use vfs::FileId;

use super::super::bodies::place_of;
use crate::refusal::caught;

/// Tells one function from the others with its name.
///
/// Needed because each type has a `new`: `Mutex::new` in a static is not the one that
/// was edited.
pub(super) struct OneFunction<'db> {
    semantics: Semantics<'db, RootDatabase>,
    place: ErasedAstId,
    /// The type that has it.
    of: Option<Adt>,
}

impl<'db> OneFunction<'db> {
    /// `None`: there is none any more.
    pub(super) fn at(db: &'db RootDatabase, place: ErasedAstId) -> Option<OneFunction<'db>> {
        let semantics = Semantics::new(db);
        // rust-analyzer panics about one that is gone.
        let written: SyntaxNode = caught(|| Ok(semantics.to_node_syntax(place.map(|id| place.file_id.ast_id_map(db).get_erased(id))))).ok()?;
        let function: Function = semantics.to_def(&ast::Fn::cast(written)?)?;
        let of: Option<Adt> = match function.as_assoc_item(db).map(|item| item.container(db)) {
            Some(AssocItemContainer::Impl(of)) => of.self_ty(db).as_adt(),
            _ => None,
        };
        Some(OneFunction { semantics, place, of })
    }

    /// The file's tree. `is_another` knows the tokens of those alone.
    pub(super) fn parse(&self, file: FileId) -> SourceFile {
        self.semantics.parse_guess_edition(file)
    }

    /// Whether this name surely stands for something else.
    pub(super) fn is_another(&self, token: &SyntaxToken) -> bool {
        self.semantics.descend_into_macros(token.clone()).iter().all(|token| self.has_another_type(token) || self.is_other(token).unwrap_or(false))
    }

    /// Whether another type is before the name.
    ///
    /// Needed for speed: to work out the types of all that is around it takes a hundred
    /// times as long.
    fn has_another_type(&self, token: &SyntaxToken) -> bool {
        let Some(type_path) = path_to(token).and_then(|path| path.qualifier()) else { return false };
        let resolved = self.semantics.scope(type_path.syntax()).and_then(|scope| scope.speculative_resolve(&type_path));
        matches!(resolved, Some(PathResolution::Def(ModuleDef::Adt(ty))) if Some(ty) != self.of)
    }

    /// `None`: nobody knows.
    fn is_other(&self, token: &SyntaxToken) -> Option<bool> {
        // It names a new thing.
        if ast::Name::can_cast(token.parent()?.kind()) {
            return Some(true);
        }
        let around: SyntaxNode = around_name(token)?;
        let function: Function = if let Some(call) = ast::MethodCallExpr::cast(around.clone()) {
            self.semantics.resolve_method_call(&call)?
        } else if matches!(around.kind(), SyntaxKind::FIELD_EXPR | SyntaxKind::RECORD_EXPR_FIELD | SyntaxKind::RECORD_PAT_FIELD) {
            return Some(true);
        } else {
            match self.semantics.resolve_path(&path_to(token)?)? {
                PathResolution::Def(ModuleDef::Function(function)) => function,
                // It can bring a module and a function.
                _ if around.ancestors().any(|node| node.kind() == SyntaxKind::USE) => return None,
                _ => return Some(true),
            }
        };
        Some(place_of(self.semantics.db, function.try_into().ok()?) != self.place)
    }
}

fn around_name(token: &SyntaxToken) -> Option<SyntaxNode> {
    ast::NameRef::cast(token.parent()?)?.syntax().parent()
}

/// The path that ends with this name.
fn path_to(token: &SyntaxToken) -> Option<ast::Path> {
    Some(ast::PathSegment::cast(around_name(token)?)?.parent_path())
}
