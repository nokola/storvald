//! What of a file an edit can change alone, and whether nothing else has to do
//! with that.

use rustc_hash::FxHashSet;
use syntax::ast::{self, AstNode, HasAttrs, HasName, HasVisibility};
use syntax::{NodeOrToken, SourceFile, SyntaxKind, SyntaxNode, WalkEvent};

use super::hashes::{Declared, declared_in, tokens_of};

/// What an edit can change alone.
pub(super) enum Part {
    /// With a body.
    Function(ast::Fn),
    Constant(ast::Const),
    Static(ast::Static),
    Type(ast::Adt),
    /// One that no other module sees.
    Use(ast::Use),
    Block(Block),
}

/// What functions are in.
pub enum Block {
    Impl(ast::Impl),
    Trait(ast::Trait),
}

impl Part {
    pub(super) fn of(node: &SyntaxNode) -> Option<Part> {
        match ast::Item::cast(node.clone())? {
            ast::Item::Fn(function) => function.body().is_some().then_some(Part::Function(function)),
            ast::Item::Const(constant) => is_plain_constant(&constant).then_some(Part::Constant(constant)),
            ast::Item::Static(of) => is_plain_static(&of).then_some(Part::Static(of)),
            ast::Item::Use(of) => is_plain_use(&of).then_some(Part::Use(of)),
            ast::Item::Impl(of) => has_plain_attributes(&of).then_some(Part::Block(Block::Impl(of))),
            ast::Item::Trait(of) => has_plain_attributes(&of).then_some(Part::Block(Block::Trait(of))),
            item => ast::Adt::cast(item.syntax().clone()).map(Part::Type),
        }
    }

    pub(super) fn name(&self) -> String {
        let name: Option<ast::Name> = match self {
            Part::Function(one) => one.name(),
            Part::Constant(one) => one.name(),
            Part::Static(one) => one.name(),
            Part::Type(one) => one.name(),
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
        one.trait_().map(|given| name_of_type(&given).unwrap_or_default())
    }
}

fn name_of_type(ty: &ast::Type) -> Option<String> {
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
            if !matches!(part, Part::Block(_)) {
                walk.skip_subtree();
            }
            match part {
                Part::Block(one) => found.blocks.push(one),
                Part::Function(one) => found.functions.push(one),
                Part::Constant(one) => found.constants.push(one),
                Part::Static(one) => found.statics.push(one),
                Part::Type(one) => found.types.push(one),
                Part::Use(_) => {}
            }
        }
        found
    }
}

/// Every name in a file outside of the bodies of functions, of what gives
/// constants and statics their value, and of plain `use`s.
pub fn names_outside(file: &SourceFile) -> FxHashSet<String> {
    let mut found: FxHashSet<String> = FxHashSet::default();
    let mut inside: Option<SyntaxNode> = None;
    let mut walk = file.syntax().preorder_with_tokens();
    while let Some(event) = walk.next() {
        match event {
            WalkEvent::Enter(NodeOrToken::Token(token)) if token.kind() == SyntaxKind::IDENT => _ = found.insert(plain(token.text()).to_string()),
            WalkEvent::Enter(NodeOrToken::Node(node)) if inside.as_ref() == Some(&node) => walk.skip_subtree(),
            WalkEvent::Enter(NodeOrToken::Node(node)) => {
                // Nothing is inside of a part but its own body.
                match Part::of(&node) {
                    Some(Part::Function(function)) => inside = function.body().map(|body| body.syntax().clone()),
                    Some(Part::Constant(constant)) => inside = constant.body().map(|value| value.syntax().clone()),
                    Some(Part::Static(of)) => inside = of.body().map(|value| value.syntax().clone()),
                    Some(Part::Use(_)) => walk.skip_subtree(),
                    Some(Part::Type(_) | Part::Block(_)) | None => {}
                }
            }
            _ => {}
        }
    }
    found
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

/// Whether nothing but code that names it depends on this function: it is no
/// method of a trait, has no items inside, and no attribute can make something
/// else of it.
///
/// The same for one that an `impl` has for a trait: nothing but what calls the
/// trait's function depends on it.
pub(super) fn is_only_named(function: &ast::Fn) -> bool {
    let is_told: bool = !is_of_trait(function.syntax()) || is_in_impl_of_trait(function.syntax());
    is_told && has_plain_attributes(function) && !has_global_items(function.body().as_ref().map(AstNode::syntax))
}

/// Also one of a trait, or of an `impl` for one: whatever uses it names it.
pub(super) fn is_plain_constant(constant: &ast::Const) -> bool {
    constant.name().is_some() && has_plain_attributes(constant) && !has_global_items(constant.body().as_ref().map(AstNode::syntax))
}

/// Whether it brings names into this module alone, and says which.
fn is_plain_use(of: &ast::Use) -> bool {
    let has_star = || of.syntax().descendants().filter_map(ast::UseTree::cast).any(|tree| tree.star_token().is_some());
    of.visibility().is_none() && has_plain_attributes(of) && !has_star()
}

pub(super) fn is_plain_static(of: &ast::Static) -> bool {
    of.name().is_some() && has_plain_attributes(of) && !has_global_items(of.body().as_ref().map(AstNode::syntax))
}

pub(super) fn is_of_trait(item: &SyntaxNode) -> bool {
    let of: Option<SyntaxNode> = item.parent().filter(|it| it.kind() == SyntaxKind::ASSOC_ITEM_LIST).and_then(|list| list.parent());
    of.is_some_and(|of| ast::Impl::cast(of).is_none_or(|of| of.trait_().is_some()))
}

pub(super) fn is_in_impl_of_trait(item: &SyntaxNode) -> bool {
    is_of_trait(item) && item.ancestors().nth(2).is_some_and(|of| ast::Impl::can_cast(of.kind()))
}

fn has_plain_attributes(item: &impl HasAttrs) -> bool {
    has_known_attributes(item.syntax()) && item.attrs().all(|attr| attr.simple_name().is_some_and(|name| PLAIN_ATTRIBUTES.contains(&name.as_str())))
}

/// Whether an item is in the program whatever that is made for.
pub(super) fn is_always_there(item: &SyntaxNode) -> bool {
    has_known_attributes(item) && !item.children().filter_map(ast::Attr::cast).any(|attr| attr.simple_name().is_some_and(|name| name == "cfg"))
}

/// Attributes that change nothing but the machine code of their function.
const PLAIN_ATTRIBUTES: [&str; 9] = ["allow", "cold", "deny", "doc", "expect", "inline", "must_use", "track_caller", "warn"];

/// Whether the item, and all it is in, have no attribute that may be a macro:
/// that one can make anything of the text.
pub(super) fn has_known_attributes(item: &SyntaxNode) -> bool {
    let is_known = |attr: ast::Attr| attr.simple_name().is_some_and(|name| PLAIN_ATTRIBUTES.contains(&name.as_str()) || OTHER_ATTRIBUTES.contains(&name.as_str()));
    let lists = item.ancestors().filter_map(ast::Item::cast).map(|around| around.syntax().children().filter_map(ast::Attr::cast).collect::<Vec<_>>());
    lists.flatten().all(is_known)
}

/// The rest of rustc's own attributes that an item can have.
const OTHER_ATTRIBUTES: [&str; 18] = [
    "automatically_derived", "bench", "cfg", "deprecated", "export_name", "forbid", "ignore", "link_section", "macro_export", "macro_use", "no_mangle", "non_exhaustive", "path", "repr", "should_panic", "target_feature", "test", "derive",
];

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

/// `type` for `r#type`.
pub fn plain(name: &str) -> &str {
    name.trim_start_matches("r#")
}
