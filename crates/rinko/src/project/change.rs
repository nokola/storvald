//! What an edit of a file can have changed.
//!
//! Most edits are inside of one function's body: that function is made again
//! and nothing else, as no other function's code depends on it. A function
//! that is new, gone, or called in another way, and a constant with another
//! value, reach the code that names them; another field reaches the code that
//! has to do with its type; another `#[derive]` reaches what calls its functions
//! for the type; a static that starts with another value reaches what gets its
//! own value from it; a new module reaches the code that names it (`reach`). Any
//! other edit, such as one of a macro, can reach anything of its crate and of those
//! that use it.

mod differences;
mod hashes;
mod heads;
mod imports;
mod outside;
mod parts;
#[cfg(test)]
mod tests;
mod users;

use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};

use rustc_hash::{FxHashMap, FxHashSet, FxHasher};
use span::{AstIdMap, Edition, ErasedFileAstId};
use syntax::ast::{self, AstNode, HasName, HasVisibility};
use syntax::{NodeOrToken, SmolStr, SourceFile, SyntaxKind, SyntaxNode, WalkEvent};

use hashes::{Declared, declared_in, hash_around, hash_of, hash_text, hash_token, hash_tokens};
use imports::{ALL, imported};
use parts::{Part, derived, functions_of_derive, has_global_items, has_known_attributes, gives_more, is_in_trait, is_of_trait, is_only_named, is_plain_attribute, is_test, is_unknown_attribute, reaches_out, tokens_that_decide, unknown_attributes};

pub use imports::{Taken, has_star, paths_with_star, stars, taken};
pub use outside::{NamesFromOutside, SearchFor};
pub use parts::{Block, Parts, has_macro, names_file_in_macro, names_outside, places_of_tests, plain, without};
pub use users::{User, aliases_of, users_of, users_of_one, users_of_static, users_of_type};

/// A file in short: enough to tell what an edit changed. White space and
/// comments count only inside of functions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Digest {
    /// With the file itself, which is one or a part of one.
    modules: Vec<ModuleDigest>,
    /// By place in `Parts::functions`.
    functions: Vec<FunctionDigest>,
    /// By place in `Parts::constants`.
    constants: Vec<ConstantDigest>,
    /// By place in `Parts::statics`.
    statics: Vec<ConstantDigest>,
    /// By place in `Parts::blocks`.
    blocks: Vec<BlockDigest>,
    /// All of these that can come and go.
    named: Vec<Named>,
    /// What each name stands for that a `use` brings.
    imports: FxHashSet<Import>,
    /// Every name outside of bodies and of those `use`s.
    names_outside: FxHashSet<String>,
    /// By place in `Parts::types`.
    types: Vec<TypeDigest>,
    aliases: Vec<AliasDigest>,
    pub has_tests: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Import {
    /// `ALL` of a `use …::*`.
    name: String,
    /// `std::fmt::Write`
    path: String,
    /// Of the `mod` around it.
    around: u64,
    /// Of a `#[cfg]`.
    attributes: u64,
    /// `pub use`, or one that a part of the program sees: others can take the name
    /// from this module.
    is_given_on: bool,
}

/// A module, without what of it is told apart.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ModuleDigest {
    /// Of the file: with no name.
    key: Key,
    /// `Key::around` of what is in it. Another one: it has other attributes, or
    /// others see it.
    inside: u64,
    rest: u64,
    /// Whether code can have to do with something in `rest` and not name the
    /// module.
    reaches_out: bool,
    /// Whether code that names the module can have to do with something in `rest`:
    /// `type Row = Vec<u8>;`
    gives_more: bool,
}

/// Which one of the file something is, whatever comes and goes before it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    kind: SyntaxKind,
    /// Of an `impl`: all before its `{`.
    name: String,
    /// Of the `impl`, `trait` and `mod`s around it, or the function.
    around: u64,
    /// How many of the same name are before it, for those with a `#[cfg]`.
    nth: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Named {
    key: Key,
    /// What rust-analyzer calls it.
    id: ErasedFileAstId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FunctionDigest {
    key: Key,
    /// All before the body, but for the names of its parameters, and whether there
    /// is one. `None`: it is a part of what is around the function.
    head: Option<u64>,
    /// All of the head that decides which calls find it: not its other
    /// parameters, and not what it returns.
    found_by: u64,
    /// A trait has it, or an `impl` for one: whatever calls the trait's function
    /// can get it, and names no place.
    is_for_trait: bool,
    /// The trait itself has it.
    is_in_trait: bool,
    body: Option<u64>,
    /// Where in the function its body starts: a comment before it moves that,
    /// and with it the places that panics name.
    body_at: u32,
    seen: Seen,
}

/// What others can see of a function's body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    Nothing,
    /// A `const fn` gives constants and lengths of arrays their value.
    Value,
    /// An `impl Trait` that it returns, or the future of an `async fn`, is a
    /// type that others use.
    Type,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ConstantDigest {
    key: Key,
    /// All but its value.
    head: u64,
    value: u64,
}

/// An `impl` or a `trait`, without the functions and constants in it that are
/// told apart.
#[derive(Clone, Debug, PartialEq, Eq)]
struct BlockDigest {
    key: Key,
    rest: u64,
    /// `Key::around` of what is in it.
    inside: u64,
    /// The type's name. Of a `trait`: its own.
    of: String,
    /// The trait that the type gets, with its path. `None`: a `trait`, or an `impl`
    /// without.
    given: Option<String>,
    /// Of an `impl`: whether a macro can make functions in it that have no name
    /// here.
    reaches_out: bool,
    /// Of a `trait`: which functions a `dyn` value of it can be asked for, in
    /// their order.
    table: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TypeDigest {
    key: Key,
    /// All but the other parts.
    head: u64,
    /// Whether its name is a value too: `struct Page;`, `struct Row(u32);`.
    is_value: bool,
    visibility: u64,
    /// Of those that change nothing but the functions that the type has by a
    /// `#[derive]`, and what rust-analyzer calls them.
    attributes: u64,
    /// The names in each `#[derive]`.
    derives: BTreeSet<String>,
    /// See `unknown_attributes`.
    unknown: BTreeSet<String>,
    /// Whether something that it is in has such an attribute.
    is_in_macro: bool,
    /// Of an enum: their names.
    variants: BTreeSet<String>,
    /// Of what is inside, of a `#[repr]` and of its own parameters: `<T>`.
    all: u64,
}

/// `type Rows = Vec<Row>;`
#[derive(Clone, Debug, PartialEq, Eq)]
struct AliasDigest {
    key: Key,
    visibility: u64,
    /// All but that.
    all: u64,
}

/// What a file had by a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Had {
    Item,
    /// `type Rows = …`, or a `pub use`. Code that has to do with it says so by the name
    /// alone.
    Alias,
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
    /// New `impl`s of a trait for a type that was there before.
    pub impls: Vec<usize>,
    /// The traits, each with its path, that a type does not have any more.
    pub lost_traits: BTreeSet<String>,
    /// What these names stand for: an edit of a function's body alone changes
    /// none.
    pub names: BTreeSet<String>,
    /// Functions that are not `const`, and are new, gone or found by other calls.
    pub function_names: BTreeSet<String>,
    /// Functions, by place, with other parameters, that return another type, or
    /// one that nobody has written out: `impl Trait`.
    pub called: Vec<usize>,
    /// Constants with another value, and `const fn`s of traits that can return
    /// another.
    pub value_names: BTreeSet<String>,
    /// The other `const fn`s that can return another value, by place.
    pub returned: Vec<usize>,
    /// Names that a `use` brings now and did not before, or the other way
    /// round: they stand for something else in this module.
    pub imports: BTreeSet<OtherImport>,
    /// The same for a `use …::*`.
    pub stars: BTreeSet<OtherStar>,
    /// With one of those: the names that this file has outside of bodies, and had before.
    pub names_in_both: BTreeSet<String>,
    /// Modules, types, aliases, traits and statics that are new or gone, or that
    /// others can take from here now and could not before.
    pub new_names: BTreeSet<String>,
    /// Those of the names in `imports` and `new_names` that this file has outside of
    /// bodies, and had before: see `These::of_heads`.
    pub heads: BTreeSet<String>,
    /// Functions that a type has for a trait now and did not before, or the other
    /// way round, or that have another head.
    pub trait_names: BTreeSet<String>,
    /// Those of them that no type had at all, or that have another head: a call by
    /// this name in a body can be one of them.
    pub method_names: BTreeSet<String>,
    /// Traits, by place in `Parts::blocks`, with something else in the tables of
    /// their `dyn` values.
    pub tables: Vec<usize>,
    /// These types have something else inside.
    pub types: Vec<usize>,
    /// The names of those types.
    pub type_names: BTreeSet<String>,
    /// Each `type Rows = …;` that stands for another type.
    pub aliases: BTreeSet<String>,
    pub derives: Vec<OtherDerives>,
    /// New or different ones with an attribute that is a macro, or a word for a
    /// `#[derive]`.
    pub types_to_ask_for: Vec<usize>,
    /// Variants that an enum has now and did not have before, or the other way
    /// round: the enum's name, and its own.
    pub variants: BTreeSet<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct OtherImport {
    pub name: String,
    /// `std::fmt::Write`
    pub path: String,
    /// See `Import`. `new_names` has the name too then.
    pub is_given_on: bool,
    /// See `Import`.
    pub attributes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct OtherStar {
    /// `super::sizes`
    pub path: String,
    pub is_gone: bool,
    /// See `Import`.
    pub attributes: u64,
}

/// A type with another `#[derive]`, or with one at another place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherDerives {
    /// Its place in `Parts::types`.
    pub at: usize,
    /// The names of all functions that the type has by a `#[derive]` of rustc's, now
    /// or before: rust-analyzer calls each of them something else now.
    pub functions: BTreeSet<&'static str>,
    /// Whether it is `Copy` or `Eq` now and was not before, or the other way
    /// round. These have no function: any code that has to do with the type can
    /// depend on them.
    pub has_other_marker: bool,
    /// It has a `#[derive]` that is a macro.
    pub has_macro: bool,
}

impl Digest {
    /// `ids`: what rust-analyzer calls each item of the file.
    pub fn of(file: &SourceFile, ids: &AstIdMap) -> Digest {
        let mut digest = Digest::default();
        // What the walk is in, the innermost last.
        let mut around: Vec<Around> = vec![Around::file(file)];
        let mut counts: FxHashMap<(SyntaxKind, String, u64), usize> = FxHashMap::default();
        let mut walk = file.syntax().preorder_with_tokens();
        while let Some(event) = walk.next() {
            let node: SyntaxNode = match event {
                WalkEvent::Enter(NodeOrToken::Node(node)) => node,
                WalkEvent::Enter(NodeOrToken::Token(token)) => {
                    if let Some(within) = around.last_mut() {
                        hash_token(&token, &mut within.rest);
                    }
                    continue;
                }
                WalkEvent::Leave(NodeOrToken::Node(node)) => {
                    around.pop_if(|within| within.node == node).into_iter().for_each(|within| within.end(&mut digest));
                    continue;
                }
                WalkEvent::Leave(_) => continue,
            };
            let Some(within) = around.last_mut() else { break };
            // That of a `use` is counted, and stands for nothing that code has.
            let id: Option<ErasedFileAstId> = ast::Item::cast(node.clone()).filter(|item| !matches!(item, ast::Item::Use(_))).map(|item| ids.ast_id(&item).erase());
            let Some(part) = Part::of(&node) else {
                if node.kind() != SyntaxKind::DOC_COMMENT {
                    (node.kind(), id).hash(&mut within.rest);
                }
                within.reaches_out |= reaches_out(&node);
                within.gives_more |= gives_more(&node);
                continue;
            };
            if let Part::Use(of) = &part {
                let around: u64 = hash_around(node.ancestors().skip(1));
                let attributes: u64 = hash_of(|to| tokens_that_decide(of).for_each(|token| hash_token(&token, to)));
                let is_given_on: bool = of.visibility().is_some();
                let of_tree = |(name, path): (String, String)| Import { name, path, around, attributes, is_given_on };
                let found: Vec<Import> = of.use_tree().into_iter().flat_map(|tree| imported(&tree, "")).map(of_tree).collect();
                within.gives_more |= is_given_on && found.iter().any(|one| one.name == ALL);
                digest.imports.extend(found);
                walk.skip_subtree();
                continue;
            }
            let (name, around_it): (String, u64) = (part.name(), hash_around(node.ancestors().skip(1)));
            let count: &mut usize = counts.entry((node.kind(), name.clone(), around_it)).or_default();
            *count += 1;
            let key = Key { kind: node.kind(), name, around: around_it, nth: *count - 1 };
            digest.named.extend(id.map(|id| Named { key: key.clone(), id }));
            if !matches!(part, Part::Block(_) | Part::Module(_)) && declared_in(&node) != Declared::Nothing {
                // All in one function are made again together: which is which
                // does not count.
                let inside = Key { kind: node.kind(), name: String::new(), around: hash_of(|to| key.hash(to)), nth: 0 };
                let items = node.descendants().skip(1).filter_map(ast::Item::cast);
                digest.named.extend(items.map(|item| Named { key: inside.clone(), id: ids.ast_id(&item).erase() }));
            }
            match part {
                Part::Constant(constant) => digest.constants.push(ConstantDigest::of(&node, constant.body(), key)),
                Part::Static(of) => digest.statics.push(ConstantDigest::of(&node, of.body(), key)),
                Part::Function(function) => {
                    digest.has_tests |= is_test(&function);
                    let one = FunctionDigest::of(&function, key, &mut within.rest);
                    within.reaches_out |= one.head.is_none();
                    if one.is_in_trait {
                        hash_table_part(&function, &mut within.table);
                    }
                    digest.functions.push(one);
                }
                Part::Type(ty) => digest.types.push(TypeDigest::of(&ty, key)),
                Part::Alias(of) => digest.aliases.push(AliasDigest::of(&of, key)),
                Part::Block(_) | Part::Module(_) => {
                    let block: Option<Block> = if let Part::Block(block) = part { Some(block) } else { None };
                    around.push(Around { inside: hash_around(node.ancestors()), node, key, block, rest: FxHasher::default(), table: FxHasher::default(), reaches_out: false, gives_more: false });
                    continue;
                }
                Part::Use(_) => {}
            }
            walk.skip_subtree();
        }
        digest.names_outside = names_outside(file);
        digest
    }
}

/// An `impl`, a `trait` or a module that `Digest::of` is in.
struct Around {
    node: SyntaxNode,
    key: Key,
    /// `None`: a module.
    block: Option<Block>,
    /// See `ModuleDigest`.
    inside: u64,
    rest: FxHasher,
    /// See `BlockDigest`.
    table: FxHasher,
    reaches_out: bool,
    gives_more: bool,
}

impl Around {
    fn file(file: &SourceFile) -> Around {
        let key = Key { kind: SyntaxKind::SOURCE_FILE, name: String::new(), around: 0, nth: 0 };
        Around { node: file.syntax().clone(), key, block: None, inside: hash_around(std::iter::empty()), rest: FxHasher::default(), table: FxHasher::default(), reaches_out: false, gives_more: false }
    }

    fn end(self, digest: &mut Digest) {
        let Around { key, block, inside, rest, table, reaches_out, gives_more, .. } = self;
        match block {
            Some(block) => digest.blocks.push(BlockDigest { key, rest: rest.finish(), inside, of: block.of(), given: block.given(), reaches_out, table: table.finish() }),
            None => digest.modules.push(ModuleDigest { key, inside, rest: rest.finish(), reaches_out, gives_more }),
        }
    }
}

/// What has to do with what the macros at these places of a file's text give:
/// that is something else now, and the text is the same. `None`: that can be
/// anything.
pub fn at_macros(text: &str, places: &[u32]) -> Option<These> {
    let mut other: String = text.to_string();
    for at in places.iter().map(|at| *at as usize) {
        other.replace_range(at..at + 1, "_");
    }
    let digest = |text: &str| {
        let file: SourceFile = SourceFile::parse(text, Edition::CURRENT).tree();
        Digest::of(&file, &AstIdMap::from_source(file.syntax()))
    };
    digest(text).changed(&digest(&other))
}

impl FunctionDigest {
    /// Puts into `around` what can reach further than to those who name the
    /// function.
    fn of(function: &ast::Fn, key: Key, around: &mut FxHasher) -> FunctionDigest {
        let body: Option<ast::BlockExpr> = function.body();
        let start_of = |node: &SyntaxNode| u32::from(node.text_range().start());
        let body_at: u32 = body.as_ref().map_or(0, |body| start_of(body.syntax()) - start_of(function.syntax()));
        if !has_known_attributes(function.syntax()) {
            hash_tokens(function.syntax(), None, around);
            return FunctionDigest { key, head: None, found_by: 0, is_for_trait: false, is_in_trait: false, body: None, body_at, seen: Seen::Nothing };
        }
        let params = || function.param_list().into_iter().flat_map(|list| list.params());
        let mut hash = FxHasher::default();
        params().filter_map(|param| param.pat()).for_each(|pat| hash_tokens(pat.syntax(), None, &mut hash));
        body.iter().for_each(|body| hash_text(body.syntax(), &mut hash));
        let (is_for_trait, is_in_trait): (bool, bool) = (is_of_trait(function.syntax()), is_in_trait(function.syntax()));
        let mut digest = FunctionDigest { key, head: None, found_by: 0, is_for_trait, is_in_trait, body: Some(hash.finish()), body_at, seen: seen_of(function) };
        if is_only_named(function) {
            digest.head = Some(hash_of(|to| hash_head(function, to)));
            digest.found_by = hash_of(|to| {
                let parts = function.syntax().children().filter(|part| matches!(part.kind(), SyntaxKind::VISIBILITY | SyntaxKind::GENERIC_PARAM_LIST | SyntaxKind::WHERE_CLAUSE));
                let itself: Option<SyntaxNode> = function.param_list().and_then(|list| list.self_param()).map(|one| one.syntax().clone());
                parts.chain(itself).for_each(|part| hash_tokens(&part, None, to));
                tokens_that_decide(function).for_each(|token| hash_token(&token, to));
            });
            return digest;
        }
        hash_tokens(function.syntax(), body.as_ref().map(AstNode::syntax), around);
        if digest.seen != Seen::Nothing || has_global_items(body.as_ref().map(AstNode::syntax)) {
            digest.body.take().hash(around);
        }
        digest
    }
}

/// Of what decides whether a `dyn` value can be asked for a trait's function: only
/// one that takes a `self`, and no types.
fn hash_table_part(function: &ast::Fn, to: &mut FxHasher) {
    if function.param_list().is_none_or(|list| list.self_param().is_none()) {
        return;
    }
    let decides = |part: &SyntaxNode| matches!(part.kind(), SyntaxKind::NAME | SyntaxKind::GENERIC_PARAM_LIST | SyntaxKind::WHERE_CLAUSE);
    function.syntax().children().filter(decides).for_each(|part| hash_tokens(&part, None, to));
    tokens_that_decide(function).for_each(|token| hash_token(&token, to));
}

/// Of all but its body and the patterns of its parameters: nobody else has to do
/// with those.
fn hash_head(function: &ast::Fn, to: &mut FxHasher) {
    function.body().is_some().hash(to);
    for part in function.syntax().children_with_tokens() {
        match part {
            NodeOrToken::Token(token) => hash_token(&token, to),
            NodeOrToken::Node(part) => match part.kind() {
                SyntaxKind::BLOCK_EXPR | SyntaxKind::DOC_COMMENT => {}
                SyntaxKind::PARAM_LIST => {
                    for param in part.children() {
                        let ty: Option<ast::Type> = ast::Param::cast(param.clone()).and_then(|param| param.ty());
                        hash_tokens(ty.as_ref().map_or(&param, AstNode::syntax), None, to);
                        param.kind().hash(to);
                    }
                }
                _ => hash_tokens(&part, None, to),
            },
        }
    }
}

impl ConstantDigest {
    fn of(item: &SyntaxNode, value: Option<ast::Expr>, key: Key) -> ConstantDigest {
        let value: Option<SyntaxNode> = value.map(|value| value.syntax().clone());
        let head: u64 = hash_of(|to| hash_tokens(item, value.as_ref(), to));
        ConstantDigest { key, head, value: hash_of(|to| value.iter().for_each(|value| hash_tokens(value, None, to))) }
    }
}

impl TypeDigest {
    fn of(ty: &ast::Adt, key: Key) -> TypeDigest {
        let inside: Option<SyntaxNode> = inside_of(ty);
        let mut parts: [FxHasher; 4] = std::array::from_fn(|_| FxHasher::default());
        let [head, visibility, attributes, all] = &mut parts;
        for part in ty.syntax().children_with_tokens() {
            match part {
                NodeOrToken::Token(token) if token.kind() == SyntaxKind::SEMICOLON => {}
                NodeOrToken::Token(token) => hash_token(&token, head),
                NodeOrToken::Node(node) => {
                    let attribute: Option<SmolStr> = ast::Attr::cast(node.clone()).and_then(|attr| attr.simple_name());
                    let to: &mut FxHasher = match attribute.as_deref() {
                        Some("derive") => &mut *attributes,
                        Some("repr") => &mut *all,
                        // `is_another` has the names of those that nobody knows.
                        Some(name) if is_plain_attribute(name) || is_unknown_attribute(name) => &mut *attributes,
                        _ if inside.as_ref() == Some(&node) || matches!(node.kind(), SyntaxKind::GENERIC_PARAM_LIST | SyntaxKind::WHERE_CLAUSE) => &mut *all,
                        _ if node.kind() == SyntaxKind::VISIBILITY => &mut *visibility,
                        // For a macro that reads it.
                        _ if node.kind() == SyntaxKind::DOC_COMMENT => &mut *attributes,
                        _ => &mut *head,
                    };
                    hash_tokens(&node, None, to);
                }
            }
        }
        let [head, visibility, attributes, all] = parts.map(|part| part.finish());
        let names = inside.iter().flat_map(|inside| inside.children()).filter_map(ast::Variant::cast).filter_map(|one| Some(plain(one.name()?.text()).to_string()));
        TypeDigest {
            key,
            head,
            is_value: matches!(ty, ast::Adt::Struct(_)) && inside.as_ref().is_none_or(|inside| inside.kind() == SyntaxKind::TUPLE_FIELD_LIST),
            visibility,
            attributes,
            derives: derived(ty.syntax()).collect(),
            unknown: unknown_attributes(ty.syntax()).collect(),
            is_in_macro: ty.syntax().parent().is_some_and(|around| !has_known_attributes(&around)),
            variants: names.collect(),
            all,
        }
    }

    /// Whether `new` is so different that the type can be anything now.
    fn is_another(&self, new: &TypeDigest) -> bool {
        // Nobody knows which functions a macro wrote that is not there any more.
        let has_lost_macro: bool = self.derives.difference(&new.derives).any(|name| functions_of_derive(name).is_none());
        has_lost_macro || self.head != new.head || !self.unknown.is_subset(&new.unknown) || self.is_in_macro || new.is_in_macro
    }

    fn has_derive_macro(&self) -> bool {
        self.derives.iter().any(|name| functions_of_derive(name).is_none())
    }
}

impl AliasDigest {
    fn of(alias: &ast::TypeAlias, key: Key) -> AliasDigest {
        let visibility: Option<SyntaxNode> = alias.visibility().map(|it| it.syntax().clone());
        let all: u64 = hash_of(|to| hash_tokens(alias.syntax(), visibility.as_ref(), to));
        AliasDigest { key, visibility: hash_of(|to| visibility.iter().for_each(|it| hash_tokens(it, None, to))), all }
    }
}

/// The list of its fields or variants.
fn inside_of(ty: &ast::Adt) -> Option<SyntaxNode> {
    ty.syntax().children().find(|node| matches!(node.kind(), SyntaxKind::RECORD_FIELD_LIST | SyntaxKind::TUPLE_FIELD_LIST | SyntaxKind::VARIANT_LIST))
}

fn seen_of(function: &ast::Fn) -> Seen {
    let returns_hidden = || function.ret_type().is_some_and(|it| it.syntax().descendants().any(|node| node.kind() == SyntaxKind::IMPL_TRAIT_TYPE));
    if function.async_token().is_some() || returns_hidden() {
        return Seen::Type;
    }
    if function.const_token().is_some() { Seen::Value } else { Seen::Nothing }
}
