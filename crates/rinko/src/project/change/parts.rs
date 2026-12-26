//! What of a file an edit can change alone, and whether nothing else has to do
//! with that.

use rustc_hash::FxHashSet;
use syntax::ast::{self, AstNode, HasAttrs, HasName, HasVisibility};
use syntax::{Edition, GreenNode, NodeOrToken, SourceFile, SyntaxKind, SyntaxNode, SyntaxToken, TextRange, WalkEvent};

use super::hashes::{Declared, declared_in, tokens_of};
use super::imports::has_star;

/// What an edit can change alone.
pub(super) enum Part {
    /// With a body, or of a trait.
    Function(ast::Fn),
    Constant(ast::Const),
    Static(ast::Static),
    Type(ast::Adt),
    Alias(ast::TypeAlias),
    Use(ast::Use),
    Block(Block),
    /// Here or in a file of its own.
    Module(ast::Module),
}

/// What functions are in.
pub enum Block {
    Impl(ast::Impl),
    Trait(ast::Trait),
}

impl Part {
    pub(super) fn of(node: &SyntaxNode) -> Option<Part> {
        match ast::Item::cast(node.clone())? {
            ast::Item::Fn(function) => (function.body().is_some() || is_in_trait(function.syntax())).then_some(Part::Function(function)),
            ast::Item::Const(constant) => is_plain_constant(&constant).then_some(Part::Constant(constant)),
            ast::Item::Static(of) => is_plain_static(&of).then_some(Part::Static(of)),
            ast::Item::Use(of) => has_told_attributes(&of).then_some(Part::Use(of)),
            ast::Item::Impl(of) => has_told_attributes(&of).then_some(Part::Block(Block::Impl(of))),
            ast::Item::Trait(of) => has_told_attributes(&of).then_some(Part::Block(Block::Trait(of))),
            ast::Item::Module(of) => (of.name().is_some() && has_told_attributes(&of)).then_some(Part::Module(of)),
            // Not the `type Item` of an `impl`.
            ast::Item::TypeAlias(of) if of.syntax().parent().is_some_and(|around| around.kind() == SyntaxKind::ASSOC_ITEM_LIST) => None,
            ast::Item::TypeAlias(of) => (of.name().is_some() && has_told_attributes(&of)).then_some(Part::Alias(of)),
            item => ast::Adt::cast(item.syntax().clone()).map(Part::Type),
        }
    }

    pub(super) fn name(&self) -> String {
        let name: Option<ast::Name> = match self {
            Part::Function(one) => one.name(),
            Part::Constant(one) => one.name(),
            Part::Static(one) => one.name(),
            Part::Type(one) => one.name(),
            Part::Alias(one) => one.name(),
            Part::Module(one) => one.name(),
            Part::Block(Block::Trait(one)) => one.name(),
            Part::Block(Block::Impl(one)) => {
                let list: Option<SyntaxNode> = one.assoc_item_list().map(|list| list.syntax().clone());
                return tokens_of(one.syntax(), list.as_ref()).map(|token| token.text().to_string()).collect::<Vec<_>>().join(" ");
            }
            Part::Use(_) => None,
        };
        name.map(|name| plain(name.text()).to_string()).unwrap_or_default()
    }
}

impl Block {
    /// See `BlockDigest::of`. Empty for an `impl` of something without a name:
    /// `impl Shape for [T]`.
    pub(super) fn of(&self) -> String {
        match self {
            Block::Trait(one) => one.name().map(|name| plain(name.text()).to_string()).unwrap_or_default(),
            Block::Impl(one) => one.self_ty().and_then(|ty| name_of_type(&ty)).unwrap_or_default(),
        }
    }

    /// See `BlockDigest::given`.
    pub(super) fn given(&self) -> Option<String> {
        let Block::Impl(one) = self else { return None };
        one.trait_().map(|given| if let ast::Type::PathType(path) = given { path.syntax().text().to_string() } else { String::new() })
    }
}

pub(super) fn name_of_type(ty: &ast::Type) -> Option<String> {
    let ast::Type::PathType(path) = ty else { return None };
    Some(plain(path.path()?.segment()?.name_ref()?.text()).to_string())
}

/// Those of a file, in the order of the source, without what is inside of
/// another.
#[derive(Default)]
pub struct Parts {
    pub functions: Vec<ast::Fn>,
    pub constants: Vec<ast::Const>,
    pub statics: Vec<ast::Static>,
    pub types: Vec<ast::Adt>,
    pub blocks: Vec<Block>,
}

impl Parts {
    pub fn of(file: &SourceFile) -> Parts {
        let mut found = Parts::default();
        let mut walk = file.syntax().preorder();
        while let Some(event) = walk.next() {
            let WalkEvent::Enter(node) = event else { continue };
            let Some(part) = Part::of(&node) else { continue };
            if !matches!(part, Part::Block(_) | Part::Module(_)) {
                walk.skip_subtree();
            }
            match part {
                Part::Block(one) => found.blocks.push(one),
                Part::Function(one) => found.functions.push(one),
                Part::Constant(one) => found.constants.push(one),
                Part::Static(one) => found.statics.push(one),
                Part::Type(one) => found.types.push(one),
                Part::Use(_) | Part::Module(_) | Part::Alias(_) => {}
            }
        }
        found
    }
}

/// Every name that stands for something in a file, outside of the bodies of
/// functions, of what gives constants and statics their value, and of `use`s but
/// for a `use …::*`: that brings other names when its path means something else.
pub fn names_outside(file: &SourceFile) -> FxHashSet<String> {
    tokens_outside(file).map(|token| plain(token.text()).to_string()).collect()
}

/// The same, each time it is there.
pub(super) fn tokens_outside(file: &SourceFile) -> impl Iterator<Item = SyntaxToken> {
    let mut inside: Option<SyntaxNode> = None;
    let mut walk = file.syntax().preorder_with_tokens();
    std::iter::from_fn(move || loop {
        match walk.next()? {
            WalkEvent::Enter(NodeOrToken::Token(token)) if token.kind() == SyntaxKind::IDENT && !gives_name(&token) => return Some(token),
            WalkEvent::Enter(NodeOrToken::Node(node)) if inside.as_ref() == Some(&node) => walk.skip_subtree(),
            WalkEvent::Enter(NodeOrToken::Node(node)) => {
                // Nothing is inside of a part but its own body.
                match Part::of(&node) {
                    Some(Part::Function(function)) => inside = function.body().map(|body| body.syntax().clone()),
                    Some(Part::Constant(constant)) => inside = constant.body().map(|value| value.syntax().clone()),
                    Some(Part::Static(of)) => inside = of.body().map(|value| value.syntax().clone()),
                    Some(Part::Use(_)) if !has_star(&node) => walk.skip_subtree(),
                    Some(Part::Type(_) | Part::Alias(_) | Part::Block(_) | Part::Module(_) | Part::Use(_)) | None => {}
                }
            }
            _ => {}
        }
    })
}

/// Whether something gets its name here: an item, a field or a parameter. It
/// stays what it is, whatever else has that name.
fn gives_name(token: &SyntaxToken) -> bool {
    token.parent().is_some_and(|node| node.kind() == SyntaxKind::NAME)
}

/// Whether an item that is no `Part` has something that code outside of its
/// module can use without a word of it here.
pub(super) fn gives_more(node: &SyntaxNode) -> bool {
    ast::Item::cast(node.clone()).is_some_and(|item| if let ast::Item::Use(of) = item { of.visibility().is_some() } else { true })
}

/// Whether an item that is no `Part` can change code that names neither the item
/// nor the module it is in.
pub(super) fn reaches_out(node: &SyntaxNode) -> bool {
    let has_attribute = |name: &str| node.children().filter_map(ast::Attr::cast).any(|attr| attr.simple_name().is_some_and(|one| one == name));
    let Some(item) = ast::Item::cast(node.clone()) else { return false };
    if !has_known_attributes(node) {
        return true;
    }
    match item {
        ast::Item::Use(_) | ast::Item::TypeAlias(_) | ast::Item::Fn(_) | ast::Item::ExternBlock(_) => false,
        ast::Item::Module(_) | ast::Item::ExternCrate(_) => has_attribute("macro_use"),
        ast::Item::MacroRules(_) => has_attribute("macro_export"),
        ast::Item::Const(constant) => has_global_items(constant.body().as_ref().map(AstNode::syntax)),
        ast::Item::Static(of) => has_global_items(of.body().as_ref().map(AstNode::syntax)),
        // What `include!` takes in is another file.
        ast::Item::MacroCall(call) => {
            let name: Option<String> = call.path().and_then(|path| Some(path.segment()?.name_ref()?.text().to_string()));
            !name.is_some_and(|name| matches!(name.as_str(), "include" | "thread_local"))
        }
        _ => true,
    }
}

/// Whether an `impl`, a type or the like is declared inside: it is the whole
/// project's. Constants, statics and functions are the body's own.
pub(super) fn has_global_items(body: Option<&SyntaxNode>) -> bool {
    let is_own = |item: &ast::Item| match item {
        ast::Item::Const(one) => has_plain_attributes(one),
        ast::Item::Static(one) => has_plain_attributes(one),
        ast::Item::Fn(one) => has_plain_attributes(one),
        item => matches!(item, ast::Item::MacroCall(_) | ast::Item::Use(_)),
    };
    body.is_some_and(|body| match declared_in(body) {
        Declared::Nothing => false,
        Declared::Own => body.descendants().filter_map(ast::Item::cast).any(|item| !is_own(&item)),
        Declared::Global => true,
    })
}

/// Whether nothing but code that names it depends on this function: it has no
/// items inside that are the project's, and no attribute can make something else
/// of it.
///
/// The same for one of a trait, or of an `impl` for one: nothing but what calls
/// the trait's function depends on it, and the trait's tables.
pub(super) fn is_only_named(function: &ast::Fn) -> bool {
    has_told_attributes(function) && !has_global_items(function.body().as_ref().map(AstNode::syntax))
}

pub(super) fn is_test(function: &ast::Fn) -> bool {
    function.attrs().any(|attr| attr.simple_name().is_some_and(|name| name == "test"))
}

/// Each item of a file that is there for tests alone: `#[cfg(test)] mod tests { … }`.
pub fn places_of_tests(file: &SourceFile, text: &str) -> Vec<TextRange> {
    const FOR_TESTS: &str = "#[cfg(test)]";
    let mut found: Vec<TextRange> = Vec::new();
    let is_for_tests = |item: &SyntaxNode| item.children().filter_map(ast::Attr::cast).any(|attr| attr.syntax().text() == FOR_TESTS);
    let mut lists: Vec<SyntaxNode> = if text.contains(FOR_TESTS) { vec![file.syntax().clone()] } else { Vec::new() };
    while let Some(list) = lists.pop() {
        for item in list.children() {
            if is_for_tests(&item) {
                found.push(item.text_range());
            } else if matches!(item.kind(), SyntaxKind::MODULE | SyntaxKind::ITEM_LIST | SyntaxKind::IMPL | SyntaxKind::TRAIT | SyntaxKind::ASSOC_ITEM_LIST) {
                lists.push(item);
            }
        }
    }
    found
}

/// The file with spaces in the place of these items: all else keeps its place.
///
/// Not by its text: to read a large file again takes longer than all else after an edit
/// of one function.
pub fn without(file: SourceFile, items: &[TextRange]) -> SourceFile {
    let mut root: SyntaxNode = file.syntax().clone();
    for place in items {
        let Some(item) = root.covering_element(*place).into_node() else { continue };
        let Some(around) = item.parent() else { continue };
        let spaces: SyntaxNode = SourceFile::parse(&" ".repeat(place.len().into()), Edition::CURRENT).syntax_node();
        let without: GreenNode = around.green().splice_children(item.index()..=item.index(), spaces.green().children().map(|one| one.to_owned()));
        root = SyntaxNode::new_root(around.replace_with(without));
    }
    SourceFile::cast(root).unwrap_or(file)
}

/// Also one of a trait, or of an `impl` for one: whatever uses it names it.
pub(super) fn is_plain_constant(constant: &ast::Const) -> bool {
    constant.name().is_some() && has_told_attributes(constant) && !has_global_items(constant.body().as_ref().map(AstNode::syntax))
}

pub(super) fn is_plain_static(of: &ast::Static) -> bool {
    of.name().is_some() && has_told_attributes(of) && !has_global_items(of.body().as_ref().map(AstNode::syntax))
}

pub(super) fn is_of_trait(item: &SyntaxNode) -> bool {
    let of: Option<SyntaxNode> = item.parent().filter(|it| it.kind() == SyntaxKind::ASSOC_ITEM_LIST).and_then(|list| list.parent());
    of.is_some_and(|of| ast::Impl::cast(of).is_none_or(|of| of.trait_().is_some()))
}

/// Not in an `impl` for one.
pub(super) fn is_in_trait(item: &SyntaxNode) -> bool {
    is_of_trait(item) && item.ancestors().nth(2).is_some_and(|of| ast::Trait::can_cast(of.kind()))
}

pub(super) fn has_plain_attributes(item: &impl HasAttrs) -> bool {
    has_known_attributes(item.syntax()) && item.attrs().all(|attr| attr.simple_name().is_some_and(|name| PLAIN_ATTRIBUTES.contains(&name.as_str())))
}

/// Whether those that decide what the item is do so for it alone.
fn has_told_attributes(item: &impl HasAttrs) -> bool {
    let is_told = |name: &str| PLAIN_ATTRIBUTES.contains(&name) || DECIDING_ATTRIBUTES.contains(&name);
    has_known_attributes(item.syntax()) && item.attrs().all(|attr| attr.simple_name().is_some_and(|name| is_told(&name)))
}

/// Of the attributes that decide whether there is an item, and what it is.
pub(super) fn tokens_that_decide(item: &impl HasAttrs) -> impl Iterator<Item = SyntaxToken> {
    let deciding = item.attrs().filter(|attr| attr.simple_name().is_some_and(|name| DECIDING_ATTRIBUTES.contains(&name.as_str())));
    deciding.flat_map(|attr| tokens_of(attr.syntax(), None).collect::<Vec<SyntaxToken>>())
}

/// Whether an item is in the program whatever that is made for.
pub(super) fn is_always_there(item: &SyntaxNode) -> bool {
    has_known_attributes(item) && !item.children().filter_map(ast::Attr::cast).any(|attr| attr.simple_name().is_some_and(|name| name == "cfg"))
}

pub(super) fn is_plain_attribute(name: &str) -> bool {
    PLAIN_ATTRIBUTES.contains(&name)
}

/// See `unknown_attributes`.
pub(super) fn is_unknown_attribute(name: &str) -> bool {
    !PLAIN_ATTRIBUTES.contains(&name) && !OTHER_ATTRIBUTES.contains(&name)
}

/// Attributes that change nothing but the machine code of their function.
const PLAIN_ATTRIBUTES: [&str; 9] = ["allow", "cold", "deny", "doc", "expect", "inline", "must_use", "track_caller", "warn"];

const DECIDING_ATTRIBUTES: [&str; 6] = ["cfg", "deprecated", "ignore", "path", "should_panic", "test"];

/// Whether the item, and all it is in, have no attribute that may be a macro:
/// that one can make anything of the text.
pub(super) fn has_known_attributes(item: &SyntaxNode) -> bool {
    item.ancestors().filter(|node| ast::Item::can_cast(node.kind())).all(|item| unknown_attributes(&item).next().is_none())
}

/// Attributes that are not rustc's: each is a macro, or a word for the macro of a
/// `#[derive]`.
pub(super) fn unknown_attributes(item: &SyntaxNode) -> impl Iterator<Item = String> {
    let names = item.children().filter_map(ast::Attr::cast).map(|attr| attr.simple_name().unwrap_or_default());
    names.filter(|name| is_unknown_attribute(name)).map(|name| name.to_string())
}

/// The rest of rustc's own attributes that an item can have.
const OTHER_ATTRIBUTES: [&str; 17] = [
    "bench", "cfg", "deprecated", "export_name", "forbid", "ignore", "link_section", "macro_export", "macro_use", "no_mangle", "non_exhaustive", "path", "repr", "should_panic", "target_feature", "test", "derive",
];

/// Whether an attribute of the item may be a macro, or a `#[derive]` is one that is
/// not rustc's.
pub fn has_macro(item: &SyntaxNode) -> bool {
    unknown_attributes(item).next().is_some() || derived(item).any(|name| functions_of_derive(&name).is_none())
}

/// Whether a macro in this source gets to see the name of the file, which has a
/// `.` in it. No other source can take the file in.
///
/// The end of the name is enough, such as `".txt"`: a macro can put it together.
pub fn names_file_in_macro(source: &SyntaxNode, name: &str) -> bool {
    let ends_it = |word: &str| {
        let last: &str = word.trim_end_matches(['"', '#']).rsplit(['"', '/', '\\']).next().unwrap_or(word);
        last.contains('.') && name.ends_with(last)
    };
    let is_it = |word: &str| word.contains(name) || ends_it(word);
    let words = source.descendants_with_tokens().filter_map(NodeOrToken::into_token).filter(|token| !token.kind().is_trivia() && is_it(token.text()));
    let sees = |node: &SyntaxNode| ast::TokenTree::can_cast(node.kind()) || (ast::Item::can_cast(node.kind()) && has_macro(node));
    words.filter_map(|word| word.parent()).any(|around| around.ancestors().any(|node| sees(&node)))
}

/// Every name in the `#[derive]`s of an item. `serde::Serialize` is two.
pub(super) fn derived(item: &SyntaxNode) -> impl Iterator<Item = String> {
    let derives = item.children().filter_map(ast::Attr::cast).filter(|attr| attr.simple_name().is_some_and(|name| name == "derive"));
    let words = derives.flat_map(|attr| tokens_of(attr.syntax(), None).filter(|token| token.kind() == SyntaxKind::IDENT).skip(1).collect::<Vec<SyntaxToken>>());
    words.map(|word| word.text().to_string())
}

/// The functions that a type gets by a `#[derive]` of rustc's, with those that
/// its trait makes of them. `None`: it is a macro.
pub(super) fn functions_of_derive(name: &str) -> Option<&'static [&'static str]> {
    Some(match name {
        "Clone" => &["clone", "clone_from"],
        "Copy" | "Eq" => &[],
        "Debug" => &["fmt"],
        "Default" => &["default"],
        "Hash" => &["hash", "hash_slice"],
        "Ord" => &["cmp", "max", "min", "clamp"],
        "PartialEq" => &["eq", "ne"],
        "PartialOrd" => &["partial_cmp", "lt", "le", "gt", "ge"],
        _ => return None,
    })
}

/// `type` for `r#type`.
pub fn plain(name: &str) -> &str {
    name.trim_start_matches("r#")
}
