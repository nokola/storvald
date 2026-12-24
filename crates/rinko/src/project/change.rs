//! What an edit of a file can have changed.
//!
//! Most edits are inside of one function's body: that function is made again
//! and nothing else, as no other function's code depends on it. A function
//! that is new, gone, or called in another way, and a constant with another
//! value, reach the code that names them; another field reaches the code that
//! has to do with its type; a static that starts with another value reaches
//! what gets its own value from it (`reach`). Any other edit (an `impl`, a new
//! static, a new type) can reach anything.

use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};

use rustc_hash::{FxHashMap, FxHasher};
use span::{AstIdMap, Edition, ErasedFileAstId};
use syntax::ast::{self, AstNode, HasAttrs, HasName};
use syntax::{NodeOrToken, SourceFile, SyntaxKind, SyntaxNode, SyntaxToken, TextSize, WalkEvent};

/// A file in short: enough to tell what an edit changed. White space and
/// comments count only inside of functions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Digest {
    /// Of all that is in neither of the others.
    outside: u64,
    /// By place in `Parts::functions`.
    functions: Vec<FunctionDigest>,
    /// By place in `Parts::constants`.
    constants: Vec<(Key, u64)>,
    /// What gives each its value, by place in `Parts::statics`. The rest of them
    /// is a part of `outside`.
    statics: Vec<u64>,
    /// All functions and constants of those two.
    named: Vec<Named>,
    /// By place in `Parts::types`. What is not inside of the type is a part of
    /// `outside`.
    types: Vec<TypeDigest>,
}

/// Which function, constant or type of the file one is, whatever comes and goes
/// before it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    kind: SyntaxKind,
    name: String,
    /// Of the `impl` or `mod` around it.
    around: u64,
    /// How many of the same name are before it, for those with a `#[cfg]`.
    nth: usize,
}

/// A function or a constant that can come and go.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Named {
    key: Key,
    /// What rust-analyzer calls it.
    id: ErasedFileAstId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FunctionDigest {
    key: Key,
    /// `None`: it is a part of `Digest::outside`.
    head: Option<u64>,
    body: Option<u64>,
    /// Where in the function its body starts: a comment before it moves that,
    /// and with it the places that panics name.
    body_at: u32,
    /// Whether those that name it can depend on its body.
    is_seen_through: bool,
}

/// Of what is inside of a struct, a union or an enum.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TypeDigest {
    key: Key,
    /// Its fields or variants, those with a name.
    parts: Vec<(String, u64)>,
    all: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changed {
    Anything,
    These(These),
}

/// All that changed, where that can be told.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct These {
    /// These functions, by their place in `Parts::functions`.
    pub functions: Vec<usize>,
    /// The same for constants.
    pub constants: Vec<usize>,
    /// Statics that start with another value.
    pub statics: Vec<usize>,
    /// What these names stand for: an edit of a function's body alone changes
    /// none.
    pub names: BTreeSet<String>,
    /// These types have something else inside.
    pub types: Vec<usize>,
    /// The names of those types.
    pub type_names: BTreeSet<String>,
    /// The names of fields and variants in them that are new, gone or of
    /// another type.
    pub part_names: BTreeSet<String>,
}

impl Digest {
    pub fn of(file: &SourceFile) -> Digest {
        let mut outside = FxHasher::default();
        let mut functions: Vec<FunctionDigest> = Vec::new();
        let mut constants: Vec<(Key, u64)> = Vec::new();
        let mut types: Vec<TypeDigest> = Vec::new();
        let mut named: Vec<Named> = Vec::new();
        let ids = AstIdMap::from_source(file.syntax());
        let mut counts: FxHashMap<(SyntaxKind, String, u64), usize> = FxHashMap::default();
        let mut key_of = |node: &SyntaxNode, name: Option<ast::Name>| {
            let (name, around): (String, u64) = (name.map(|name| plain(name.text()).to_string()).unwrap_or_default(), hash_around(node));
            let count: &mut usize = counts.entry((node.kind(), name.clone(), around)).or_default();
            *count += 1;
            Key { kind: node.kind(), name, around, nth: *count - 1 }
        };
        let mut statics: Vec<u64> = Vec::new();
        let mut walk = file.syntax().preorder_with_tokens();
        while let Some(event) = walk.next() {
            let WalkEvent::Enter(element) = event else { continue };
            let node: &SyntaxNode = match &element {
                NodeOrToken::Node(node) => node,
                NodeOrToken::Token(token) => {
                    hash_token(token, &mut outside);
                    continue;
                }
            };
            let id: Option<ErasedFileAstId> = ast::Item::cast(node.clone()).map(|item| ids.ast_id(&item).erase());
            let Some(part) = Part::of(node) else {
                (node.kind(), id).hash(&mut outside);
                continue;
            };
            walk.skip_subtree();
            match part {
                Part::Constant(constant) => {
                    let key: Key = key_of(node, constant.name());
                    named.extend(id.map(|id| Named { key: key.clone(), id }));
                    constants.push((key, hash_of(|to| hash_tokens(node, None, to))));
                }
                Part::Function(function) => {
                    let key: Key = key_of(node, function.name());
                    named.extend(id.map(|id| Named { key: key.clone(), id }));
                    if let Some(body) = function.body().filter(|body| has_items(Some(body.syntax()))) {
                        let items = body.syntax().descendants().filter_map(ast::Item::cast);
                        items.for_each(|item| ids.ast_id(&item).erase().hash(&mut outside));
                    }
                    functions.push(FunctionDigest::of(&function, key, &mut outside));
                }
                Part::Static(of) => {
                    let value: Option<SyntaxNode> = of.body().map(|value| value.syntax().clone());
                    id.hash(&mut outside);
                    hash_tokens(node, value.as_ref(), &mut outside);
                    statics.push(hash_of(|to| value.iter().for_each(|value| hash_tokens(value, None, to))));
                }
                Part::Type(ty) => types.push(TypeDigest::of(&ty, key_of(node, ty.name()), &mut outside)),
            }
        }
        Digest { outside: outside.finish(), functions, constants, statics, named, types }
    }

    /// What is different in `new`.
    pub fn changed(&self, new: &Digest) -> Changed {
        if self.outside != new.outside || self.gives_id_to_another(new) {
            return Changed::Anything;
        }
        let mut these = These::default();
        let mut old: FxHashMap<&Key, &FunctionDigest> = self.functions.iter().map(|one| (&one.key, one)).collect();
        for (at, one) in new.functions.iter().enumerate() {
            let Some(old) = old.remove(&one.key) else {
                // One with its name can have been there before.
                these.functions.push(at);
                these.names.insert(one.key.name.clone());
                continue;
            };
            if one.head != old.head || (one.is_seen_through && one.body != old.body) {
                these.names.insert(one.key.name.clone());
            }
            if one != old {
                these.functions.push(at);
            }
        }
        let gone = old.into_keys();
        let mut old: FxHashMap<&Key, u64> = self.constants.iter().map(|(key, hash)| (key, *hash)).collect();
        these.constants = (0..).zip(&new.constants).filter(|(_, (key, hash))| old.remove(key) != Some(*hash)).map(|(at, _)| at).collect();
        let changed = these.constants.iter().map(|at| &new.constants[*at].0);
        these.names.extend(gone.chain(changed).chain(old.into_keys()).map(|key| key.name.clone()));
        // As `outside` is the same, the statics and the types are the same ones.
        these.statics = (0..).zip(self.statics.iter().zip(&new.statics)).filter(|(_, (old, new))| old != new).map(|(at, _)| at).collect();
        for (at, (old, new)) in self.types.iter().zip(&new.types).enumerate().filter(|(_, (old, new))| old != new) {
            these.types.push(at);
            these.type_names.insert(new.key.name.clone());
            let of_one = |one: &TypeDigest, other: &TypeDigest| one.parts.iter().filter(|part| !other.parts.contains(part)).map(|(name, _)| name.clone()).collect::<Vec<_>>();
            these.part_names.extend(of_one(old, new).into_iter().chain(of_one(new, old)));
        }
        Changed::These(these)
    }
}

impl Digest {
    /// Whether rust-analyzer calls one function what it called another before.
    ///
    /// Needed because the id has 16 bits for the name and the place: with 100
    /// functions in a file, one file in thirteen has two with the same ones. They
    /// are then told apart by their order, which a new function can change.
    fn gives_id_to_another(&self, new: &Digest) -> bool {
        let old: FxHashMap<ErasedFileAstId, &Key> = self.named.iter().map(|one| (one.id, &one.key)).collect();
        new.named.iter().any(|one| old.get(&one.id).is_some_and(|key| **key != one.key))
    }
}

/// What has to do with what the macros at these places of a file's text give:
/// that is something else now, and the text is the same.
pub fn at_macros(text: &str, places: &[u32]) -> Changed {
    let mut other: String = text.to_string();
    for at in places.iter().map(|at| *at as usize) {
        other.replace_range(at..at + 1, "_");
    }
    let digest = |text: &str| Digest::of(&SourceFile::parse(text, Edition::CURRENT).tree());
    digest(text).changed(&digest(&other))
}

impl FunctionDigest {
    /// Puts into `outside` what can reach further than to those who name the
    /// function.
    fn of(function: &ast::Fn, key: Key, outside: &mut FxHasher) -> FunctionDigest {
        let body: Option<ast::BlockExpr> = function.body();
        let start_of = |node: &SyntaxNode| u32::from(node.text_range().start());
        let body_at: u32 = body.as_ref().map_or(0, |body| start_of(body.syntax()) - start_of(function.syntax()));
        if !has_known_attributes(function.syntax()) {
            hash_tokens(function.syntax(), None, outside);
            return FunctionDigest { key, head: None, body: None, body_at, is_seen_through: false };
        }
        let hash_head = |to: &mut FxHasher| hash_tokens(function.syntax(), body.as_ref().map(AstNode::syntax), to);
        let mut hash = FxHasher::default();
        body.iter().for_each(|body| body.syntax().text().for_each_chunk(|part| part.hash(&mut hash)));
        let mut digest = FunctionDigest { key, head: None, body: Some(hash.finish()), body_at, is_seen_through: is_seen_through(function) };
        if is_only_named(function) {
            digest.head = Some(hash_of(hash_head));
            return digest;
        }
        hash_head(outside);
        if digest.is_seen_through || has_items(body.as_ref().map(AstNode::syntax)) {
            digest.body.take().hash(outside);
        }
        digest
    }
}

impl TypeDigest {
    /// Puts into `outside` what is not inside of the type.
    fn of(ty: &ast::Adt, key: Key, outside: &mut FxHasher) -> TypeDigest {
        let inside: Option<SyntaxNode> = inside_of(ty);
        hash_tokens(ty.syntax(), inside.as_ref(), outside);
        let parts = inside.iter().flat_map(|inside| inside.children()).filter(|node| matches!(node.kind(), SyntaxKind::RECORD_FIELD | SyntaxKind::VARIANT));
        let name_of = |part: &SyntaxNode| part.children().find_map(ast::Name::cast).map(|name| plain(name.text()).to_string());
        TypeDigest {
            key,
            parts: parts.filter_map(|part| Some((name_of(&part)?, hash_of(|to| hash_tokens(&part, None, to))))).collect(),
            all: hash_of(|to| inside.iter().for_each(|inside| hash_tokens(inside, None, to))),
        }
    }
}

/// The list of its fields or variants.
fn inside_of(ty: &ast::Adt) -> Option<SyntaxNode> {
    ty.syntax().children().find(|node| matches!(node.kind(), SyntaxKind::RECORD_FIELD_LIST | SyntaxKind::TUPLE_FIELD_LIST | SyntaxKind::VARIANT_LIST))
}

/// What an edit can change alone.
enum Part {
    /// With a body.
    Function(ast::Fn),
    Constant(ast::Const),
    Static(ast::Static),
    Type(ast::Adt),
}

impl Part {
    fn of(node: &SyntaxNode) -> Option<Part> {
        match ast::Item::cast(node.clone())? {
            ast::Item::Fn(function) => function.body().is_some().then_some(Part::Function(function)),
            ast::Item::Const(constant) => is_plain_constant(&constant).then_some(Part::Constant(constant)),
            ast::Item::Static(of) => is_plain_static(&of).then_some(Part::Static(of)),
            item => ast::Adt::cast(item.syntax().clone()).map(Part::Type),
        }
    }
}

/// Those of a file, in the order of the source, without what is inside of
/// another.
#[derive(Default)]
pub struct Parts {
    pub functions: Vec<ast::Fn>,
    pub constants: Vec<ast::Const>,
    pub statics: Vec<ast::Static>,
    pub types: Vec<ast::Adt>,
}

impl Parts {
    pub fn of(file: &SourceFile) -> Parts {
        let mut found = Parts::default();
        let mut walk = file.syntax().preorder();
        while let Some(event) = walk.next() {
            let WalkEvent::Enter(node) = event else { continue };
            let Some(part) = Part::of(&node) else { continue };
            walk.skip_subtree();
            match part {
                Part::Function(one) => found.functions.push(one),
                Part::Constant(one) => found.constants.push(one),
                Part::Static(one) => found.statics.push(one),
                Part::Type(one) => found.types.push(one),
            }
        }
        found
    }
}

/// What is something else too when a name is, or can be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum User {
    Nothing,
    /// A constant or a function: `const WIDE: f32 = 2.0 * NARROW;`.
    Named(String),
    /// Another name for the same type.
    Type(String),
    /// A static gets its value from it: its place in `Parts::statics`.
    Static(usize),
    /// That can't be told.
    Anything,
}

impl User {
    fn constant(constant: &ast::Const) -> User {
        match constant.name().filter(|_| is_plain_constant(constant)) {
            Some(name) => User::Named(plain(name.text()).to_string()),
            None => User::Anything,
        }
    }
}

/// What of the file is something else when a function or a constant with this
/// name is. `text`: the file's.
///
/// Not among them: a function whose body alone names it. `Built::names` has
/// what a body names, with all that macros put there.
pub fn users_of(name: &str, file: &SourceFile, text: &str) -> Vec<User> {
    places_of(name, file, text).map(|token| user_of(&token)).filter(|user| *user != User::Nothing).collect()
}

/// As `users_of`, for a static that starts with another value.
pub fn users_of_static(name: &str, file: &SourceFile, text: &str) -> Vec<User> {
    places_of(name, file, text).map(|token| user_of_static(&token)).filter(|user| *user != User::Nothing).collect()
}

/// As `users_of`, when a type with this name has something else inside. Not
/// among them: other types it is in, and functions. The code of those tells
/// itself which types it has to do with (`Read::Type`).
pub fn users_of_type(name: &str, file: &SourceFile, text: &str) -> Vec<User> {
    places_of(name, file, text).map(|token| user_of_type(&token)).filter(|user| *user != User::Nothing).collect()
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

fn has_around(token: &SyntaxToken, kind: SyntaxKind) -> bool {
    token.parent_ancestors().any(|node| node.kind() == kind)
}

fn is_within(token: &SyntaxToken, node: Option<&SyntaxNode>) -> bool {
    node.is_some_and(|node| node.text_range().contains_range(token.text_range()))
}

/// The outermost function or constant that a token is in.
fn item_around(token: &SyntaxToken) -> Option<SyntaxNode> {
    token.parent_ancestors().filter(|node| matches!(node.kind(), SyntaxKind::FN | SyntaxKind::CONST)).last()
}

fn constant_around(token: &SyntaxToken) -> Option<ast::Const> {
    item_around(token).and_then(ast::Const::cast)
}

/// The body of the function that a token is in, if it is in that.
fn body_around(token: &SyntaxToken) -> Option<SyntaxNode> {
    let body: ast::BlockExpr = item_around(token).and_then(ast::Fn::cast)?.body()?;
    is_within(token, Some(body.syntax())).then(|| body.syntax().clone())
}

fn user_of(token: &SyntaxToken) -> User {
    if let Some(name) = other_name(token) {
        return name.map_or(User::Nothing, User::Named);
    }
    if let Some(body) = body_around(token) {
        // `reach` finds the users of a function that others see through.
        return if has_items(Some(&body)) { User::Anything } else { User::Nothing };
    }
    if let Some(constant) = constant_around(token) {
        let is_its_name: bool = is_within(token, constant.name().as_ref().map(AstNode::syntax));
        return if is_its_name { User::Nothing } else { User::constant(&constant) };
    }
    user_outside(token)
}

/// As `user_of`, when a static with this name starts with another value.
fn user_of_static(token: &SyntaxToken) -> User {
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
    match item_around(token).and_then(ast::Fn::cast) {
        Some(function) if has_items(function.body().as_ref().map(AstNode::syntax)) => User::Anything,
        // It may be asked for the value while the program is made.
        Some(function) if function.const_token().is_some() => function.name().map_or(User::Anything, |name| User::Named(plain(name.text()).to_string())),
        Some(_) => User::Nothing,
        None => constant_around(token).map_or_else(|| user_outside(token), |constant| User::constant(&constant)),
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
    let file: Option<SourceFile> = token.parent_ancestors().last().and_then(SourceFile::cast);
    let at = value.zip(file).and_then(|(of, file)| Parts::of(&file).statics.iter().position(|one| *one == of));
    at.map_or(User::Anything, User::Static)
}

fn user_of_type(token: &SyntaxToken) -> User {
    if let Some(name) = other_name(token) {
        return name.map_or(User::Nothing, User::Type);
    }
    let body: Option<SyntaxNode> = body_around(token);
    if body.as_ref().is_some_and(|body| !has_items(Some(body))) {
        return User::Nothing;
    }
    // The length of an array, or the number of a variant, can be the type's
    // size.
    if has_around(token, SyntaxKind::CONST_ARG) {
        return User::Anything;
    }
    if let Some(constant) = constant_around(token) {
        return User::constant(&constant);
    }
    let is_unknown_macro = |node: SyntaxNode| match node.kind() {
        SyntaxKind::MACRO_CALL => ast::MacroCall::cast(node).and_then(|call| call.path()).is_none_or(|path| !path.syntax().text().to_string().ends_with("thread_local")),
        kind => matches!(kind, SyntaxKind::MACRO_RULES | SyntaxKind::MACRO_DEF),
    };
    if body.is_none() && token.parent_ancestors().any(is_unknown_macro) {
        return User::Anything;
    }
    match token.parent_ancestors().find_map(ast::TypeAlias::cast) {
        Some(alias) if !is_of_trait(alias.syntax()) => alias.name().map_or(User::Anything, |name| User::Type(plain(name.text()).to_string())),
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

/// `type` for `r#type`.
pub fn plain(name: &str) -> &str {
    name.trim_start_matches("r#")
}

/// Whether others can see what is in the function's body: a `const fn` gives
/// constants and lengths of arrays their value, and an `impl Trait` it returns,
/// or the future of an `async fn`, is a type others use.
fn is_seen_through(function: &ast::Fn) -> bool {
    let returns_hidden = || function.ret_type().is_some_and(|it| it.syntax().descendants().any(|node| node.kind() == SyntaxKind::IMPL_TRAIT_TYPE));
    function.const_token().is_some() || function.async_token().is_some() || returns_hidden()
}

/// Whether an `impl`, a type or the like is declared inside: it is the whole
/// project's.
fn has_items(body: Option<&SyntaxNode>) -> bool {
    body.is_some_and(|body| body.descendants().any(|node| ast::Item::can_cast(node.kind()) && !matches!(node.kind(), SyntaxKind::MACRO_CALL | SyntaxKind::USE)))
}

/// Whether nothing but code that names it depends on this function: it is no
/// method of a trait, has no items inside, and no attribute can make something
/// else of it.
fn is_only_named(function: &ast::Fn) -> bool {
    !is_of_trait(function.syntax()) && has_plain_attributes(function) && !has_items(function.body().as_ref().map(AstNode::syntax))
}

fn is_plain_constant(constant: &ast::Const) -> bool {
    constant.name().is_some() && !is_of_trait(constant.syntax()) && has_plain_attributes(constant) && !has_items(constant.body().as_ref().map(AstNode::syntax))
}

fn is_plain_static(of: &ast::Static) -> bool {
    of.name().is_some() && has_plain_attributes(of) && !has_items(of.body().as_ref().map(AstNode::syntax))
}

fn is_of_trait(item: &SyntaxNode) -> bool {
    let of: Option<SyntaxNode> = item.parent().filter(|it| it.kind() == SyntaxKind::ASSOC_ITEM_LIST).and_then(|list| list.parent());
    of.is_some_and(|of| ast::Impl::cast(of).is_none_or(|of| of.trait_().is_some()))
}

fn has_plain_attributes(item: &impl HasAttrs) -> bool {
    has_known_attributes(item.syntax()) && item.attrs().all(|attr| attr.simple_name().is_some_and(|name| PLAIN_ATTRIBUTES.contains(&name.as_str())))
}

/// Attributes that change nothing but the machine code of their function.
const PLAIN_ATTRIBUTES: [&str; 9] = ["allow", "cold", "deny", "doc", "expect", "inline", "must_use", "track_caller", "warn"];

/// Whether the item, and all it is in, have no attribute that may be a macro:
/// that one can make anything of the text.
fn has_known_attributes(item: &SyntaxNode) -> bool {
    let is_known = |attr: ast::Attr| attr.simple_name().is_some_and(|name| PLAIN_ATTRIBUTES.contains(&name.as_str()) || OTHER_ATTRIBUTES.contains(&name.as_str()));
    let lists = item.ancestors().filter_map(ast::Item::cast).map(|around| around.syntax().children().filter_map(ast::Attr::cast).collect::<Vec<_>>());
    lists.flatten().all(is_known)
}

/// The rest of rustc's own attributes that an item can have.
const OTHER_ATTRIBUTES: [&str; 17] = [
    "automatically_derived", "bench", "cfg", "deprecated", "export_name", "forbid", "ignore", "link_section", "macro_export", "macro_use", "no_mangle", "non_exhaustive", "path", "repr", "should_panic", "target_feature", "test",
];

/// Of the items around this one, without what else is in them.
fn hash_around(item: &SyntaxNode) -> u64 {
    hash_of(|to| {
        for around in item.ancestors().skip(1).filter(|node| matches!(node.kind(), SyntaxKind::IMPL | SyntaxKind::TRAIT | SyntaxKind::MODULE)) {
            let list: Option<SyntaxNode> = around.children().find(|node| matches!(node.kind(), SyntaxKind::ASSOC_ITEM_LIST | SyntaxKind::ITEM_LIST));
            hash_tokens(&around, list.as_ref(), to);
        }
    })
}

/// Of all tokens in it, but for those in `without`.
fn hash_tokens(node: &SyntaxNode, without: Option<&SyntaxNode>, to: &mut FxHasher) {
    let is_left_out = |token: &SyntaxToken| without.is_some_and(|without| without.text_range().contains_range(token.text_range()));
    node.descendants_with_tokens().filter_map(|it| it.into_token()).filter(|token| !is_left_out(token)).for_each(|token| hash_token(&token, to));
}

fn hash_token(token: &SyntaxToken, to: &mut FxHasher) {
    if !matches!(token.kind(), SyntaxKind::WHITESPACE | SyntaxKind::COMMENT) && !is_doc_for_people(token) {
        (token.kind(), token.text()).hash(to);
    }
}

/// Whether it is a `///` or a `//!` that no macro reads. `clap` makes the text
/// of `--help` of those on the fields of a type.
fn is_doc_for_people(token: &SyntaxToken) -> bool {
    if !matches!(token.kind(), SyntaxKind::INNER_DOC_COMMENT | SyntaxKind::OUTER_DOC_COMMENT) {
        return false;
    }
    // One in the call of a macro is a plain token of it.
    let is_doc: bool = token.parent().is_some_and(|parent| parent.kind() == SyntaxKind::DOC_COMMENT);
    is_doc && token.parent_ancestors().filter(|node| ast::Item::can_cast(node.kind())).all(|item| !has_macro(&item))
}

/// Whether an attribute of the item is a macro, or a `#[derive]` of one that is
/// not rustc's.
pub fn has_macro(item: &SyntaxNode) -> bool {
    let is_macro = |attr: ast::Attr| match attr.simple_name() {
        Some(name) if name == "derive" => {
            let words = attr.syntax().descendants_with_tokens().filter_map(|it| it.into_token()).filter(|token| token.kind() == SyntaxKind::IDENT);
            words.skip_while(|word| word.text() == "derive").any(|word| !RUSTC_DERIVES.contains(&word.text()))
        }
        Some(name) => !PLAIN_ATTRIBUTES.contains(&name.as_str()) && !OTHER_ATTRIBUTES.contains(&name.as_str()),
        None => true,
    };
    item.children().filter_map(ast::Attr::cast).any(is_macro)
}

const RUSTC_DERIVES: [&str; 9] = ["Clone", "Copy", "Debug", "Default", "Eq", "Hash", "Ord", "PartialEq", "PartialOrd"];

fn hash_of(work: impl FnOnce(&mut FxHasher)) -> u64 {
    let mut hash = FxHasher::default();
    work(&mut hash);
    hash.finish()
}

#[cfg(test)]
mod tests {
    use syntax::Edition;

    use super::*;

    fn parse(text: &str) -> SourceFile {
        SourceFile::parse(text, Edition::Edition2024).tree()
    }

    fn changed(old: &str, new: &str) -> Changed {
        Digest::of(&parse(old)).changed(&Digest::of(&parse(new)))
    }

    /// These functions and names, nothing else.
    fn these(functions: &[usize], names: &[&str]) -> Changed {
        Changed::These(These { functions: functions.to_vec(), names: names.iter().map(|name| name.to_string()).collect(), ..These::default() })
    }

    const GAME: &str = "struct Game { score: u32 }\nconst STEP: u32 = 1;\nimpl Game {\n    fn step(&mut self) { self.score += STEP; }\n    const fn best() -> u32 { 10 }\n}\nfn all() -> impl Iterator<Item = u32> { 0..3 }\n";

    #[test]
    fn an_edit_in_a_body_changes_that_function_alone() {
        assert_eq!(changed(GAME, &GAME.replace("+= STEP", "+= 2")), these(&[0], &[]));
        let new = parse(&GAME.replace("+= STEP", "+= 2"));
        assert!(Parts::of(&new).functions[0].syntax().text().to_string().contains("+= 2"));
    }

    #[test]
    fn what_a_macro_gives_is_a_part_of_what_it_is_in() {
        let text = "fn icon() -> &'static [u8] { include_bytes!(\"a.png\") }\npub static ALL: &[&[u8]] = &[include_bytes!(\"a.png\"), include_bytes!(\"b.png\")];\nconst ONE: &[u8] = include_bytes!(\"b.png\");\nmacro_rules! more { () => { include_bytes!(\"c.png\") } }\n";
        let of = |name: &str| at_macros(text, &text.match_indices("include_bytes!").map(|(at, _)| at as u32).filter(|at| text[*at as usize..].starts_with(&format!("include_bytes!(\"{name}"))).collect::<Vec<u32>>());
        assert_eq!(of("a"), Changed::These(These { functions: vec![0], statics: vec![0], ..These::default() }));
        assert_eq!(of("b"), Changed::These(These { statics: vec![0], constants: vec![0], names: ["ONE".to_string()].into(), ..These::default() }));
        assert_eq!(of("c"), Changed::Anything);
    }

    #[test]
    fn a_comment_or_a_blank_line_changes_nothing() {
        assert_eq!(changed(GAME, &GAME.replace("impl Game", "\n// the rules\nimpl Game")), these(&[], &[]));
        // The function's own: its body starts later in it.
        assert_eq!(changed(GAME, &GAME.replace("const fn best", "/// So far.\n    const fn best")), these(&[1], &[]));
        let with_docs = |doc: &str| GAME.replace("struct Game { ", &format!("//! {doc}\n\n/// {doc}\nstruct Game {{ /** {doc} */ ")).replace("impl Game", &format!("/// {doc}\nimpl Game"));
        assert_eq!(changed(&with_docs("One"), &with_docs("Other")), these(&[], &[]));
    }

    #[test]
    fn a_macro_can_read_a_doc_comment() {
        let text = |derives: &str, doc: &str| format!("#[derive({derives})]\nstruct Options {{\n    /// {doc}\n    path: u32,\n}}\n");
        assert_eq!(changed(&text("Clone, Debug", "a"), &text("Clone, Debug", "b")), these(&[], &[]));
        assert_ne!(changed(&text("Clone, clap::Parser", "a"), &text("Clone, clap::Parser", "b")), these(&[], &[]));
        let item = |doc: &str| format!("#[component]\nmod all {{\n    /// {doc}\n    pub fn one() {{}}\n}}\n");
        assert_eq!(changed(&item("a"), &item("b")), Changed::Anything);
    }

    #[test]
    fn a_function_that_comes_goes_or_is_called_in_another_way_changes_its_name() {
        assert_eq!(changed(GAME, &GAME.replace("&mut self", "&mut self, by: u32")), these(&[0], &["step"]));
        assert_eq!(changed(GAME, &GAME.replace("fn all", "fn one() {}\nfn all")), these(&[2], &["one"]));
        assert_eq!(changed(&GAME.replace("fn all", "fn one() {}\nfn all"), GAME), these(&[], &["one"]));
        assert_eq!(changed(GAME, &GAME.replace("    const fn", "    #[inline]\n    fn one(&self) {}\n    const fn")), these(&[1], &["one"]));
        // Another function of the same name.
        assert_eq!(changed(GAME, &(GAME.to_string() + "fn step() {}")), these(&[3], &["step"]));
    }

    #[test]
    fn what_others_see_of_a_body_changes_its_name() {
        assert_eq!(changed(GAME, &GAME.replace("{ 10 }", "{ 11 }")), these(&[1], &["best"]));
        assert_eq!(changed(GAME, &GAME.replace("0..3", "0..4")), these(&[2], &["all"]));
    }

    #[test]
    fn a_constant_changes_its_name() {
        let another = These { constants: vec![0], names: BTreeSet::from(["STEP".to_string()]), ..These::default() };
        assert_eq!(changed(GAME, &GAME.replace("= 1", "= 2")), Changed::These(another));
        assert_eq!(changed(GAME, &GAME.replace("const STEP: u32 = 1;", "")), these(&[], &["STEP"]));
    }

    #[test]
    fn a_static_that_starts_with_another_value_changes_alone() {
        let text: &str = "const STEP: u32 = 1;\npub static ALL: &[u32] = &[1, 2];\npub static ONE: u32 = 1;\n";
        assert_eq!(changed(text, &text.replace("static ONE: u32 = 1", "static ONE: u32 = 2")), Changed::These(These { statics: vec![1], ..These::default() }));
        for anything in [text.replace("ONE: u32", "ONE: u64"), text.replace("pub static ONE", "pub static mut ONE"), text.to_string() + "static TWO: u32 = 2;"] {
            assert_eq!(changed(text, &anything), Changed::Anything, "{anything}");
        }
    }

    #[test]
    fn a_static_reaches_what_gets_its_value_from_it() {
        let with = |text: &str| users_of_static("PAGE", &parse(text), text);
        assert_eq!(with("static PAGE: Page = Page { wide: 1 }; static ALL: &[&Page] = &[&PAGE, &home::PAGE]; fn show() { draw(PAGE.wide) } pub use home::PAGE; impl View for Home { const PAGE: &'static Page = &PAGE; }"), []);
        assert_eq!(with("static ONE: u32 = 1; static WIDE: u32 = PAGE.wide; const HIGH: u32 = PAGE.high; const fn all() -> u32 { PAGE.all }"), [User::Static(1), User::Named("HIGH".to_string()), User::Named("all".to_string())]);
        for anything in ["use home::PAGE as HOME;", "macro_rules! page { () => { PAGE.wide } }", "thread_local! { static WIDE: u32 = PAGE.wide; }"] {
            assert_eq!(with(anything), [User::Anything], "{anything}");
        }
    }

    #[test]
    fn another_field_changes_its_type() {
        let Changed::These(these) = changed(GAME, &GAME.replace("score: u32", "score: u64, name: String")) else { panic!("anything") };
        assert_eq!((these.types, these.functions, these.names.len()), (vec![0], vec![], 0));
        assert_eq!(these.type_names.into_iter().collect::<Vec<_>>(), ["Game"]);
        assert_eq!(these.part_names.into_iter().collect::<Vec<_>>(), ["name", "score"]);
        let new = parse("const SIZE: u32 = 1; fn one() { struct Inside; } enum Two { A, B }");
        assert_eq!(Parts::of(&new).types[0].syntax().text().to_string(), "enum Two { A, B }");
    }

    #[test]
    fn a_type_a_trait_or_an_attribute_can_change_anything() {
        assert_eq!(changed(GAME, &GAME.replace("struct Game", "#[derive(Clone)]\nstruct Game")), Changed::Anything);
        assert_eq!(changed(GAME, &(GAME.to_string() + "struct Other;")), Changed::Anything);
        assert_eq!(changed(GAME, &GAME.replace("fn all", "#[test]\nfn one() {}\nfn all")), Changed::Anything);
        assert_eq!(changed(GAME, &(GAME.to_string() + "impl Drop for Game { fn drop(&mut self) {} }")), Changed::Anything);
        assert_eq!(changed(GAME, &GAME.replace("+= STEP", "+= { impl Copy for Game {} 1 }")), Changed::Anything);
    }

    #[test]
    fn a_macro_can_make_anything_of_what_it_is_an_attribute_of() {
        for around in ["#[tokio::main]\nfn main() { 1 }", "#[async_trait]\nimpl Game { fn one() { 1 } }", "#[gen]\nmod game { const ONE: u32 = 1; }"] {
            assert_eq!(changed(around, &around.replace("1", "2")), Changed::Anything, "{around}");
        }
        let test: &str = "#[cfg(windows)]\nmod game { #[test] fn one() { 1 } }";
        assert_eq!(changed(test, &test.replace("1", "2")), these(&[0], &[]));
    }

    #[test]
    fn a_name_reaches_what_is_made_of_it() {
        let with = |text: &str| users_of("PAD", &parse(text), text);
        assert_eq!(with("const PAD: f32 = 1.0; fn show() { draw(PAD) } use sizes::PAD; struct Sizes { PAD: f32 }"), []);
        assert_eq!(with("const WIDE: f32 = PAD * 2.0; use sizes::PAD as SPACE;"), ["WIDE", "SPACE"].map(|name| User::Named(name.to_string())));
        assert_eq!(with("static ALL: f32 = PAD;"), [User::Static(0)]);
        for anything in ["struct Row { cells: [u8; PAD] }", "fn row() -> [u8; PAD] { todo!() }", "static ALL: [u8; PAD] = todo!();", "macro_rules! pad { () => { PAD } }", "#[serde(default = \"PAD\")] struct Row;", "impl Wide for Row { const WIDE: f32 = PAD; }"] {
            assert_eq!(with(anything), [User::Anything], "{anything}");
        }
    }

    #[test]
    fn a_type_reaches_its_other_names_and_constants() {
        let with = |text: &str| users_of_type("Row", &parse(text), text);
        assert_eq!(with("struct Row { a: u8 } struct Table { rows: Vec<Row> } impl Row { fn new() -> Row { Row { a: 1 } } } static ROWS: Vec<Row> = vec![]; thread_local! { static ROW: Row = Row::new(); }"), []);
        assert_eq!(with("type Line = Row; use table::Row as Other; const SIZE: usize = size_of::<Row>();"), [User::Type("Line".to_string()), User::Type("Other".to_string()), User::Named("SIZE".to_string())]);
        for anything in ["struct Bytes([u8; size_of::<Row>()]);", "macro_rules! row { () => { [u8; size_of::<Row>()] } }"] {
            assert_eq!(with(anything), [User::Anything], "{anything}");
        }
    }
}
