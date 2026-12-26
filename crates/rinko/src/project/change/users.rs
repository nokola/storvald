//! What in a file is made of something with a certain name, outside of the
//! bodies of functions.

use syntax::ast::{self, AstNode, HasName};
use syntax::{SourceFile, SyntaxKind, SyntaxNode, SyntaxToken, TextSize};

use super::parts::{has_global_items, is_always_there, is_of_trait, is_plain_constant, is_plain_static, plain};

/// What is something else too when a name is, or can be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum User {
    Nothing,
    /// Another name for the same.
    Alias(String),
    /// A constant or a `const fn` gets its value from it.
    Value(String),
    /// A static does.
    Static(ast::Static),
    /// That can't be told.
    Anything,
}

impl User {
    fn value(name: Option<ast::Name>) -> User {
        name.map_or(User::Anything, |name| User::Value(plain(name.text()).to_string()))
    }

    fn constant(constant: &ast::Const) -> User {
        if is_plain_constant(constant) { User::value(constant.name()) } else { User::Anything }
    }
}

/// What of the file is something else when a function or a constant with this
/// name is. `text`: the file's.
///
/// Not among them: a function whose body alone names it. `Built::names` has
/// what a body names, with all that macros put there.
pub fn users_of(name: &str, file: &SourceFile, text: &str) -> Vec<User> {
    users_with(user_of, name, file, text)
}

/// As `users_of`, for one of many functions with this name. `is_another`: whether
/// the name stands for another one there.
pub fn users_of_one(name: &str, file: &SourceFile, text: &str, is_another: impl Fn(&SyntaxToken) -> bool) -> Vec<User> {
    let mut outermost = Outermost::default();
    let users = places_of(name, file, text).map(|token| (user_of(&token, &mut outermost), token));
    users.filter(|(user, token)| *user != User::Nothing && !is_another(token)).map(|(user, _)| user).collect()
}

/// The other names that a `use` gives a function with this name.
pub fn aliases_of(name: &str, file: &SourceFile, text: &str) -> Vec<String> {
    places_of(name, file, text).filter_map(|token| other_name(&token).flatten()).collect()
}

/// As `users_of`, for a static that starts with another value.
///
/// With each: the static that its module declares by that name. `None`: it may
/// be one of another module.
pub fn users_of_static(name: &str, file: &SourceFile, text: &str) -> Vec<(User, Option<ast::Static>)> {
    let mut outermost = Outermost::default();
    let users = places_of(name, file, text).map(|token| (user_of_static(&token, &mut outermost), token)).filter(|(user, _)| *user != User::Nothing);
    let own = |token: &SyntaxToken| {
        let mut statics = module_of(token)?.children().filter_map(ast::Static::cast);
        statics.find(|of| is_always_there(of.syntax()) && of.name().is_some_and(|name| plain(name.text()) == plain(token.text())))
    };
    users.map(|(user, token)| (user, own(&token))).collect()
}

/// Where a name without a path is looked up first. `None`: it has one, a macro
/// may give it another, or it is in a function, which can have its own `use`.
pub(super) fn module_of(token: &SyntaxToken) -> Option<SyntaxNode> {
    let is_other: bool = has_around(token, SyntaxKind::TOKEN_TREE) || has_around(token, SyntaxKind::FN) || token.parent_ancestors().find_map(ast::Path::cast).is_some_and(|path| path.qualifier().is_some());
    token.parent_ancestors().filter(|_| !is_other).find(|node| matches!(node.kind(), SyntaxKind::ITEM_LIST | SyntaxKind::SOURCE_FILE))
}

/// As `users_of`, when a type with this name has something else inside. Not
/// among them: other types it is in, functions and statics. The code of those
/// tells itself which types it has to do with (`Read::Type`).
pub fn users_of_type(name: &str, file: &SourceFile, text: &str) -> Vec<User> {
    users_with(user_of_type, name, file, text)
}

fn users_with(user_of: fn(&SyntaxToken, &mut Outermost) -> User, name: &str, file: &SourceFile, text: &str) -> Vec<User> {
    let mut outermost = Outermost::default();
    places_of(name, file, text).map(|token| user_of(&token, &mut outermost)).filter(|user| *user != User::Nothing).collect()
}

fn places_of<'a>(name: &'a str, file: &'a SourceFile, text: &'a str) -> impl Iterator<Item = SyntaxToken> + 'a {
    let is_part_of_name = |one: char| one.is_alphanumeric() || one == '_';
    let is_whole = move |at: usize| !text[..at].ends_with(is_part_of_name) && !text[at + name.len()..].starts_with(is_part_of_name);
    let places = text.match_indices(name).map(|(at, _)| at).filter(move |at| is_whole(*at));
    let tokens = places.filter_map(|at| file.syntax().token_at_offset(TextSize::new(at as u32)).right_biased());
    tokens.filter(move |token| match token.kind() {
        // For a macro: `#[serde(default = "two")]`.
        SyntaxKind::STRING => has_around(token, SyntaxKind::ATTR),
        _ => plain(token.text()) == name,
    })
}

pub(super) fn has_around(token: &SyntaxToken, kind: SyntaxKind) -> bool {
    token.parent_ancestors().any(|node| node.kind() == kind)
}

fn is_within(token: &SyntaxToken, node: Option<&SyntaxNode>) -> bool {
    node.is_some_and(|node| node.text_range().contains_range(token.text_range()))
}

/// The innermost function, constant or static that a token is in.
fn item_around(token: &SyntaxToken) -> Option<ast::Item> {
    let items = token.parent_ancestors().filter(|node| matches!(node.kind(), SyntaxKind::FN | SyntaxKind::CONST | SyntaxKind::STATIC));
    items.filter_map(ast::Item::cast).next()
}

/// The function, constant or static around a token that is in no other one.
///
/// Kept from one token to the next: a page's function has thousands of them.
#[derive(Default)]
pub(super) struct Outermost {
    item: Option<SyntaxNode>,
    has_global_items: bool,
}

impl Outermost {
    /// Whether what a token is in declares something for the whole project.
    fn is_beside_global_items(&mut self, token: &SyntaxToken) -> bool {
        if !is_within(token, self.item.as_ref()) {
            self.item = token.parent_ancestors().filter(|node| matches!(node.kind(), SyntaxKind::FN | SyntaxKind::CONST | SyntaxKind::STATIC)).last();
            self.has_global_items = self.item.as_ref().is_some_and(|item| item.children().any(|part| has_global_items(Some(&part))));
        }
        self.has_global_items
    }
}

fn is_in_body(token: &SyntaxToken, function: &ast::Fn) -> bool {
    is_within(token, function.body().as_ref().map(AstNode::syntax))
}

pub(super) fn user_of(token: &SyntaxToken, outermost: &mut Outermost) -> User {
    if let Some(name) = other_name(token) {
        return name.map_or(User::Nothing, User::Alias);
    }
    if outermost.is_beside_global_items(token) {
        return User::Anything;
    }
    match item_around(token) {
        // `reach` finds the users of a function that others see something of.
        Some(ast::Item::Fn(function)) if is_in_body(token, &function) => User::Nothing,
        Some(ast::Item::Const(constant)) if is_within(token, constant.name().as_ref().map(AstNode::syntax)) => User::Nothing,
        Some(ast::Item::Const(constant)) => User::constant(&constant),
        _ => user_outside(token),
    }
}

/// As `user_of`, when a static with this name starts with another value.
pub(super) fn user_of_static(token: &SyntaxToken, outermost: &mut Outermost) -> User {
    if other_name(token).is_some_and(|name| name.is_some()) {
        return User::Anything;
    }
    // The name of something else.
    if token.parent().is_some_and(|node| node.kind() == SyntaxKind::NAME) {
        return User::Nothing;
    }
    // The program reads it where it is, whatever it was at the start.
    let has_only_address: bool = token.parent_ancestors().find_map(ast::PathExpr::cast).and_then(|path| path.syntax().parent()).is_some_and(|around| around.kind() == SyntaxKind::REF_EXPR);
    if has_only_address {
        return User::Nothing;
    }
    if outermost.is_beside_global_items(token) {
        return User::Anything;
    }
    match item_around(token) {
        // It may be asked for the value while the program is made.
        Some(ast::Item::Fn(function)) if function.const_token().is_some() => User::value(function.name()),
        Some(ast::Item::Fn(_)) => User::Nothing,
        Some(ast::Item::Const(constant)) => User::constant(&constant),
        _ => user_outside(token),
    }
}

/// Of a token in no function and in no constant.
fn user_outside(token: &SyntaxToken) -> User {
    // The name of a field or a module stands for something else.
    let is_new_name: bool = token.parent().is_some_and(|node| node.kind() == SyntaxKind::NAME);
    if is_new_name || has_around(token, SyntaxKind::USE) {
        return User::Nothing;
    }
    let around: Option<ast::Static> = token.parent_ancestors().find_map(ast::Static::cast);
    let value = around.filter(|of| is_plain_static(of) && is_within(token, of.body().as_ref().map(AstNode::syntax)));
    value.map_or(User::Anything, User::Static)
}

pub(super) fn user_of_type(token: &SyntaxToken, outermost: &mut Outermost) -> User {
    if let Some(name) = other_name(token) {
        return name.map_or(User::Nothing, User::Alias);
    }
    let item: Option<ast::Item> = item_around(token);
    let is_in_a_body: bool = matches!(&item, Some(ast::Item::Fn(function)) if is_in_body(token, function));
    if is_in_a_body && !outermost.is_beside_global_items(token) {
        return User::Nothing;
    }
    // The length of an array, or the number of a variant, can be the type's
    // size.
    if has_around(token, SyntaxKind::CONST_ARG) {
        return User::Anything;
    }
    if let Some(ast::Item::Const(constant)) = item {
        return User::constant(&constant);
    }
    let is_unknown_macro = |node: SyntaxNode| match node.kind() {
        SyntaxKind::MACRO_CALL => ast::MacroCall::cast(node).and_then(|call| call.path()).is_none_or(|path| !path.syntax().text().to_string().ends_with("thread_local")),
        kind => matches!(kind, SyntaxKind::MACRO_RULES | SyntaxKind::MACRO_DEF),
    };
    if !is_in_a_body && token.parent_ancestors().any(is_unknown_macro) {
        return User::Anything;
    }
    match token.parent_ancestors().find_map(ast::TypeAlias::cast) {
        Some(alias) if !is_of_trait(alias.syntax()) => alias.name().map_or(User::Anything, |name| User::Alias(plain(name.text()).to_string())),
        _ => User::Nothing,
    }
}

/// `use sizes::NARROW as WIDE;`
///
/// `None`: no such place. `Some(None)`: the token is the other name itself.
fn other_name(token: &SyntaxToken) -> Option<Option<String>> {
    let tree: ast::UseTree = token.parent_ancestors().find_map(ast::UseTree::cast)?;
    let rename: ast::Rename = tree.rename()?;
    let name: ast::Name = rename.name()?;
    let is_other_name: bool = is_within(token, Some(rename.syntax()));
    Some((!is_other_name).then(|| plain(name.text()).to_string()))
}
