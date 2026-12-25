//! What a file takes out of modules, by `use` or by a path.

use rustc_hash::FxHashSet;
use syntax::{SourceFile, SyntaxNode};
use syntax::ast::{self, AstNode, HasName};

use super::parts::plain;

/// What `imported` calls the names of a `use …::*`.
pub(super) const ALL: &str = "*";

/// Whether a `use` in it takes in all names of something.
pub fn has_star(of: &SyntaxNode) -> bool {
    of.descendants().filter_map(ast::UseTree::cast).any(|tree| tree.star_token().is_some())
}

/// Of each `use` that takes in all names of something: `::super::sizes`.
pub fn paths_with_star(file: &SourceFile) -> Vec<String> {
    let trees = file.syntax().descendants().filter_map(ast::Use::cast).filter_map(|of| of.use_tree());
    trees.flat_map(|tree| imported(&tree, "")).filter(|(name, _)| name == ALL).map(|(_, path)| path).collect()
}

/// What a file takes out of another module.
#[derive(Default)]
pub struct Taken {
    pub names: FxHashSet<String>,
    /// `use super::*;`
    pub is_all: bool,
}

/// `from`: what the other module can be called here: `super`, or its name.
pub fn taken(file: &SourceFile, from: &[String]) -> Taken {
    let mut found = Taken::default();
    let mut add = |path: &str, is_all: bool| {
        let mut parts = path.rsplit("::").map(str::trim);
        let name: Option<&str> = if is_all { None } else { parts.next() };
        if parts.next().is_some_and(|module| from.iter().any(|one| one == module)) {
            found.is_all |= is_all;
            found.names.extend(name.map(|name| plain(name).to_string()));
        }
    };
    for node in file.syntax().descendants() {
        if let Some(tree) = ast::Use::cast(node.clone()).and_then(|of| of.use_tree()) {
            imported(&tree, "").iter().for_each(|(name, path)| add(path, name == ALL));
        } else if let Some(path) = ast::Path::cast(node).filter(|path| path.qualifier().is_some()) {
            add(&path.syntax().text().to_string(), false);
        }
    }
    found
}

/// What each name stands for that a `use` brings. `before`: the path around the
/// braces.
pub(super) fn imported(tree: &ast::UseTree, before: &str) -> Vec<(String, String)> {
    let own: String = tree.path().map(|path| path.syntax().text().to_string()).unwrap_or_default();
    let path: String = if own == "self" || own.is_empty() { before.to_string() } else { format!("{before}::{own}") };
    if tree.star_token().is_some() {
        return vec![(ALL.to_string(), path)];
    }
    if let Some(list) = tree.use_tree_list() {
        return list.use_trees().flat_map(|tree| imported(&tree, &path)).collect();
    }
    let renamed: Option<String> = tree.rename().map(|rename| rename.name().map_or_else(|| "_".to_string(), |name| name.text().to_string()));
    let name: String = renamed.unwrap_or_else(|| path.rsplit("::").next().unwrap_or_default().to_string());
    vec![(plain(&name).to_string(), path)]
}
