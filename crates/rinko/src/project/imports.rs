//! What each `use`, and each macro in an attribute, names in the project's own source.
//!
//! Needed where crates were left out (`left_out`): a `use` of a trait that is not
//! there is no mistake to rust-analyzer when another trait has a method of the
//! same name. Neither is a `#[derive]` that would give a type such a method.

use hir::{ModuleDef, PathResolution, ScopeDef, Semantics};
use hir_def::nameres::crate_def_map;
use hir_def::nameres::diagnostics::DefDiagnosticKind;
use hir_def::{ModuleId, TraitId};
use ide_db::RootDatabase;
use rustc_hash::FxHashSet;
use syntax::ast::{self, AstNode};
use syntax::{Edition, SourceFile};
use vfs::FileId;

use super::load::Loaded;

/// One name of a `use`, or its `*`.
struct Import {
    path: Option<ast::Path>,
    is_glob: bool,
    /// With the names of the lists around it.
    text: String,
    is_in_function: bool,
}

fn imports_in(file: &SourceFile) -> impl Iterator<Item = Import> {
    let names = file.syntax().descendants().filter_map(ast::UseTree::cast).filter(|tree| tree.use_tree_list().is_none());
    names.map(|tree| {
        let paths: Vec<ast::Path> = tree.syntax().ancestors().filter_map(ast::UseTree::cast).filter_map(|tree| tree.path()).collect();
        let is_glob: bool = tree.star_token().is_some();
        let mut text: Vec<String> = paths.iter().rev().map(|path| path.syntax().text().to_string()).collect();
        text.extend(is_glob.then(|| "*".to_string()));
        Import {
            // `{*}` has the path of the list around it.
            path: tree.path().or(paths.into_iter().next()),
            is_glob,
            text: text.join("::"),
            is_in_function: tree.syntax().ancestors().any(|it| ast::Fn::can_cast(it.kind())),
        }
    })
}

fn named_by(semantics: &Semantics<'_, RootDatabase>, import: &Import) -> Option<ModuleDef> {
    match semantics.resolve_path(import.path.as_ref()?)? {
        PathResolution::Def(def) => Some(def),
        _ => None,
    }
}

/// The traits that functions of the project have a `use` for of their own.
pub fn traits_in_functions(loaded: &Loaded) -> Vec<TraitId> {
    let semantics = Semantics::new(&loaded.db);
    let mut found: Vec<TraitId> = Vec::new();
    for (id, _) in loaded.files.live().filter(|(_, path)| path.extension().is_some_and(|it| it == "rs")) {
        for import in imports_in(&semantics.parse_guess_edition(id)).filter(|import| import.is_in_function) {
            match named_by(&semantics, &import) {
                Some(ModuleDef::Trait(of)) => found.push(of.into()),
                Some(ModuleDef::Module(of)) if import.is_glob => {
                    let scope = of.scope(&loaded.db, None).into_iter();
                    found.extend(scope.filter_map(|(_, one)| if let ScopeDef::ModuleDef(ModuleDef::Trait(of)) = one { Some(TraitId::from(of)) } else { None }));
                }
                _ => {}
            }
        }
    }
    found
}

/// Whether the file has a `use` or an attribute that `old`, an earlier text of it,
/// does not have, and that names something that is not there.
pub fn has_new_unknown(loaded: &Loaded, file: FileId, old: &str) -> bool {
    let semantics = Semantics::new(&loaded.db);
    let (old, now): (SourceFile, SourceFile) = (SourceFile::parse(old, Edition::CURRENT).tree(), semantics.parse_guess_edition(file));
    let known: FxHashSet<String> = imports_in(&old).map(|import| import.text).collect();
    let is_unknown = |import: Import| match (named_by(&semantics, &import), import.is_glob) {
        (None, _) => true,
        (Some(ModuleDef::Module(of)), true) => lacks_names(&loaded.db, of.into()),
        _ => false,
    };
    if imports_in(&now).filter(|import| !known.contains(&import.text)).any(is_unknown) {
        return true;
    }
    let text_of = |attribute: &ast::Attr| attribute.syntax().text().to_string();
    let known: FxHashSet<String> = attributes_in(&old).map(|attribute| text_of(&attribute)).collect();
    attributes_in(&now).filter(|attribute| !known.contains(&text_of(attribute))).any(|attribute| is_unknown_macro(&semantics, &attribute))
}

fn attributes_in(file: &SourceFile) -> impl Iterator<Item = ast::Attr> {
    file.syntax().descendants().filter_map(ast::Attr::cast)
}

/// Whether the attribute is a macro that is not there, or a `#[derive]` of one.
fn is_unknown_macro(semantics: &Semantics<'_, RootDatabase>, attribute: &ast::Attr) -> bool {
    let of_derive: Option<Vec<Option<hir::Macro>>> = attribute.meta().and_then(|meta| semantics.resolve_derive_macro(&meta));
    match of_derive {
        Some(macros) => macros.iter().any(Option::is_none),
        None => attribute.path().is_some_and(|path| semantics.resolve_path(&path).is_none()),
    }
}

/// Whether the module has a `use` of something that is not there.
fn lacks_names(db: &RootDatabase, of: ModuleId) -> bool {
    let all = crate_def_map(db, of.krate(db)).diagnostics();
    all.iter().any(|one| one.in_module == of && matches!(one.kind, DefDiagnosticKind::UnresolvedImport { .. }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_has_the_lists_around_it() {
        let file = SourceFile::parse("use a::{b::{self, c as d}, {*}, e::*};\nfn f() {\n    use ::g::h;\n}\n", Edition::CURRENT).tree();
        let found: Vec<(String, String, bool, bool)> = imports_in(&file).map(|one| (one.text, one.path.unwrap().syntax().text().to_string(), one.is_glob, one.is_in_function)).collect();
        let one = |text: &str, path: &str, is_glob: bool, is_in_function: bool| (text.to_string(), path.to_string(), is_glob, is_in_function);
        assert_eq!(found, [one("a::b::self", "self", false, false), one("a::b::c", "c", false, false), one("a::*", "a", true, false), one("a::e::*", "e", true, false), one("::g::h", "::g::h", false, true)]);
    }
}
