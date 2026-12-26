//! The C libraries that source says its functions are in.

use std::ops::ControlFlow;

use base_db::{Crate, FileId};
use hir_def::nameres::crate_def_map;
use hir_def::src::HasSource;
use hir_def::{ExternBlockId, HasModule, Lookup};
use hir_expand::attrs::{AstPathExt, expand_cfg_attr};
use hir_ty::db::HirDatabase;
use syntax::ast::{self, AstNode, AstToken, HasAttrs};
use syntax::{NodeOrToken, SyntaxKind, SyntaxToken};

use super::locations::written_place;
use super::sections::modules_in_order;

/// A library as `#[link(name = "…")]` names it, or a build script's
/// `cargo::rustc-link-lib`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Linked {
    pub name: String,
    pub kind: LinkedKind,
    /// The name is its file's: `user32.dll`.
    pub is_file_name: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LinkedKind {
    /// Of a crate that says nothing the linker takes either: a library that is
    /// loaded, or one whose code becomes part of the program.
    Any,
    Static,
    /// A framework of macOS.
    Framework,
}

/// The same with the attribute's place: a file, and how many bytes come before
/// it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedAt {
    pub linked: Linked,
    pub place: (FileId, u32),
}

impl Linked {
    /// Of a build script's words: `foo`, `static=foo`, `dylib:+verbatim=foo.so`.
    pub fn of_script(words: &str) -> Linked {
        let (about, name) = words.split_once('=').unwrap_or(("", words));
        let (kind, changes) = about.split_once(':').unwrap_or((about, ""));
        // `foo:bar`: `bar` in the place of the name that the source has.
        let name: &str = name.split_once(':').filter(|_| !changes.contains("+verbatim")).map_or(name, |(_, renamed)| renamed);
        Linked { name: name.to_string(), kind: kind_of(kind), is_file_name: changes.contains("+verbatim") }
    }
}

fn kind_of(kind: &str) -> LinkedKind {
    match kind {
        "static" | "static-nobundle" => LinkedKind::Static,
        "framework" => LinkedKind::Framework,
        _ => LinkedKind::Any,
    }
}

/// Those that this `extern` block names.
pub fn linked_by(db: &dyn HirDatabase, block: ExternBlockId) -> Vec<LinkedAt> {
    let source = block.lookup(db).source(db);
    let krate: Crate = block.krate(db);
    let mut found: Vec<LinkedAt> = Vec::new();
    expand_cfg_attr(source.value.attrs(), || krate.cfg_options(db), |meta, attribute| {
        if let ast::Meta::TokenTreeMeta(meta) = meta
            && meta.path().is1("link")
            && let Some(linked) = meta.token_tree().and_then(|args| linked_of(&args))
        {
            let place = written_place(db, source.file_id, attribute.syntax().text_range().start());
            found.push(LinkedAt { linked, place: (place.file_id.file_id(db), place.range.start().into()) });
        }
        ControlFlow::<()>::Continue(())
    });
    found
}

/// Those that all `extern` blocks of a crate name.
///
/// Needed because a crate can say it once, at a block of its own without any
/// function: `#[link(name = "foo")] extern {}`.
#[salsa::tracked(returns(ref))]
pub fn linked_in(db: &dyn HirDatabase, krate: Crate) -> Vec<LinkedAt> {
    modules_in_order(crate_def_map(db, krate)).into_iter().flat_map(|module| module.scope.extern_blocks()).flat_map(|block| linked_by(db, block)).collect()
}

/// `(name = "foo", kind = "static", modifiers = "+verbatim")`. `None`: it has no
/// name.
fn linked_of(args: &ast::TokenTree) -> Option<Linked> {
    let tokens: Vec<SyntaxToken> = args.syntax().children_with_tokens().filter_map(NodeOrToken::into_token).filter(|token| !token.kind().is_trivia()).collect();
    let value = |name: &str| {
        let [_, _, text] = tokens.array_windows().find(|[key, sign, _]| key.text() == name && sign.kind() == SyntaxKind::EQ)?;
        Some(ast::String::cast(text.clone())?.value().ok()?.into_owned())
    };
    let is_file_name: bool = value("modifiers").is_some_and(|modifiers| modifiers.contains("+verbatim"));
    Some(Linked { name: value("name")?, kind: kind_of(value("kind").as_deref().unwrap_or_default()), is_file_name })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_scripts_words_name_a_library() {
        let linked = |name: &str, kind: LinkedKind, is_file_name: bool| Linked { name: name.into(), kind, is_file_name };
        assert_eq!(Linked::of_script("foo"), linked("foo", LinkedKind::Any, false));
        assert_eq!(Linked::of_script("dylib=foo"), linked("foo", LinkedKind::Any, false));
        assert_eq!(Linked::of_script("static:+whole-archive=foo"), linked("foo", LinkedKind::Static, false));
        assert_eq!(Linked::of_script("dylib:+verbatim=libfoo.so.1"), linked("libfoo.so.1", LinkedKind::Any, true));
        assert_eq!(Linked::of_script("framework=Metal"), linked("Metal", LinkedKind::Framework, false));
        assert_eq!(Linked::of_script("dylib=foo:bar"), linked("bar", LinkedKind::Any, false));
    }
}
