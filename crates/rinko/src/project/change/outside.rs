//! Which names of a file an edit elsewhere can reach.
//!
//! Needed for speed: a search for a name reads a file as Rust only when it can
//! find something there. Each page of a program has a `PAGE`, and means its own.

use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{self, AstNode, HasName};
use syntax::{NodeOrToken, SourceFile, SyntaxKind, SyntaxNode, SyntaxToken, WalkEvent};

use super::hashes::{Declared, declared_in};
use super::parts::{is_always_there, plain};
use super::users::{Outermost, User, has_around, module_of, user_of, user_of_static, user_of_type};

/// What a search is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchFor {
    /// `users_of`, `aliases_of`
    Values,
    /// `users_of_static`
    Statics,
    /// `users_of_type`
    Types,
}

/// The names that each search can find something by, and that are not those of
/// the module they are in.
#[derive(Debug, Default)]
pub struct NamesFromOutside {
    values: FxHashSet<Box<str>>,
    statics: FxHashSet<Box<str>>,
    types: FxHashSet<Box<str>>,
}

/// What a module declares by itself.
#[derive(Default)]
struct Own {
    values: FxHashSet<String>,
    types: FxHashSet<String>,
}

type UserOf = fn(&SyntaxToken, &mut Outermost) -> User;

impl NamesFromOutside {
    pub fn of(file: &SourceFile) -> NamesFromOutside {
        let mut found = NamesFromOutside::default();
        let mut outermost = Outermost::default();
        let mut modules: FxHashMap<SyntaxNode, Own> = FxHashMap::default();
        let mut walk = file.syntax().preorder_with_tokens();
        while let Some(event) = walk.next() {
            let token: SyntaxToken = match event {
                WalkEvent::Enter(NodeOrToken::Token(token)) => token,
                WalkEvent::Enter(NodeOrToken::Node(node)) if is_plain_body(&node) => {
                    walk.skip_subtree();
                    continue;
                }
                _ => continue,
            };
            for name in names_in(&token) {
                let searches: [(&mut FxHashSet<Box<str>>, UserOf); 3] = [(&mut found.values, user_of), (&mut found.statics, user_of_static), (&mut found.types, user_of_type)];
                if searches.iter().all(|(names, _)| names.contains(name)) {
                    continue;
                }
                let module: Option<&Own> = module_of(&token).map(|module| &*modules.entry(module.clone()).or_insert_with(|| Own::of(&module)));
                for (at, (names, user_of)) in searches.into_iter().enumerate() {
                    let is_own: bool = module.is_some_and(|own| if at == SearchFor::Types as usize { own.types.contains(name) } else { own.values.contains(name) });
                    if !is_own && !names.contains(name) && user_of(&token, &mut outermost) != User::Nothing {
                        names.insert(name.into());
                    }
                }
            }
        }
        found
    }

    pub fn has(&self, name: &str, search: SearchFor) -> bool {
        match search {
            SearchFor::Values => self.values.contains(name),
            SearchFor::Statics => self.statics.contains(name),
            SearchFor::Types => self.types.contains(name),
        }
    }
}

impl Own {
    fn of(module: &SyntaxNode) -> Own {
        let mut own = Own::default();
        for item in module.children().filter(is_always_there).filter_map(ast::Item::cast) {
            let (names, name): (&mut FxHashSet<String>, Option<ast::Name>) = match &item {
                ast::Item::Const(one) => (&mut own.values, one.name()),
                ast::Item::Fn(one) => (&mut own.values, one.name()),
                ast::Item::Static(one) => (&mut own.values, one.name()),
                ast::Item::Trait(one) => (&mut own.types, one.name()),
                ast::Item::TypeAlias(one) => (&mut own.types, one.name()),
                item => (&mut own.types, ast::Adt::cast(item.syntax().clone()).and_then(|one| one.name())),
            };
            names.extend(name.map(|name| plain(name.text()).to_string()));
        }
        own
    }
}

/// The body of a function whose own names say what it has to do with
/// (`Built::names`).
fn is_plain_body(node: &SyntaxNode) -> bool {
    let is_body = || node.parent().and_then(ast::Fn::cast).is_some_and(|function| function.const_token().is_none());
    node.kind() == SyntaxKind::BLOCK_EXPR && is_body() && declared_in(node) == Declared::Nothing
}

/// Of the text in an attribute: each word. A macro may take it for a name.
fn names_in(token: &SyntaxToken) -> Vec<&str> {
    match token.kind() {
        SyntaxKind::IDENT => vec![plain(token.text())],
        SyntaxKind::STRING if has_around(token, SyntaxKind::ATTR) => token.text().split(|one: char| !one.is_alphanumeric() && one != '_').filter(|word| !word.is_empty()).collect(),
        _ => Vec::new(),
    }
}
