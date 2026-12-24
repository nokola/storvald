//! Numbers that tell whether a part of a file is the same. White space and
//! comments do not count.

use std::hash::{Hash, Hasher};
use std::ops::Deref;

use rustc_hash::FxHasher;
use syntax::ast::{self, AstNode};
use syntax::{GreenNode, NodeOrToken, SyntaxKind, SyntaxNode, SyntaxToken, TextRange, TextSize, WalkEvent};

use super::parts::has_macro;

/// Of the items among these that have others in them, without those.
pub(super) fn hash_around(nodes: impl Iterator<Item = SyntaxNode>) -> u64 {
    hash_of(|to| {
        for around in nodes.filter(|node| matches!(node.kind(), SyntaxKind::IMPL | SyntaxKind::TRAIT | SyntaxKind::MODULE)) {
            let list: Option<SyntaxNode> = around.children().find(|node| matches!(node.kind(), SyntaxKind::ASSOC_ITEM_LIST | SyntaxKind::ITEM_LIST));
            hash_tokens(&around, list.as_ref(), to);
        }
    })
}

/// The tree without places in the file. To walk it takes a tenth of the time.
type GreenTree = <GreenNode as Deref>::Target;

/// Of all tokens in it that count, but for those in `without`.
pub(super) fn hash_tokens(node: &SyntaxNode, without: Option<&SyntaxNode>, to: &mut FxHasher) {
    let has_read_docs: bool = node.ancestors().filter(|node| ast::Item::can_cast(node.kind())).any(|item| has_macro(&item));
    hash_tree(node.green(), node.text_range().start(), without.map(|without| without.text_range()), has_read_docs, to);
}

/// `start`: its place in the file. `has_read_docs`: see `is_doc_for_people`.
fn hash_tree(tree: &GreenTree, start: TextSize, without: Option<TextRange>, has_read_docs: bool, to: &mut FxHasher) {
    let mut at: TextSize = start;
    for child in tree.children() {
        match child {
            NodeOrToken::Node(node) => {
                let range = TextRange::at(at, node.text_len());
                if without != Some(range) && (has_read_docs || node.kind().0 != SyntaxKind::DOC_COMMENT as u16) {
                    hash_tree(node, at, without, has_read_docs, to);
                }
                at = range.end();
            }
            NodeOrToken::Token(token) => {
                if !matches!(SyntaxKind::from(token.kind().0), SyntaxKind::WHITESPACE | SyntaxKind::COMMENT) {
                    (token.kind().0, token.text()).hash(to);
                }
                at += token.text_len();
            }
        }
    }
}

/// Of the whole text of a body, with white space and comments: they move the
/// places that panics name.
pub(super) fn hash_text(body: &SyntaxNode, to: &mut FxHasher) {
    fn add(tree: &GreenTree, to: &mut FxHasher) {
        for child in tree.children() {
            match child {
                NodeOrToken::Node(node) => add(node, to),
                NodeOrToken::Token(token) => token.text().hash(to),
            }
        }
    }
    add(body.green(), to);
}

/// What is declared inside of something.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Declared {
    Nothing,
    /// Constants, statics and functions.
    Own,
    /// More than that.
    Global,
}

pub(super) fn declared_in(node: &SyntaxNode) -> Declared {
    fn look(tree: &GreenTree, found: Declared) -> Declared {
        tree.children().filter_map(|child| child.into_node()).fold(found, |found, node| {
            let own: Declared = match SyntaxKind::from(node.kind().0) {
                SyntaxKind::MACRO_CALL | SyntaxKind::USE => Declared::Nothing,
                SyntaxKind::CONST | SyntaxKind::STATIC | SyntaxKind::FN => Declared::Own,
                kind if ast::Item::can_cast(kind) => Declared::Global,
                _ => Declared::Nothing,
            };
            if found == Declared::Global { found } else { look(node, found.max(own)) }
        })
    }
    look(node.green(), Declared::Nothing)
}

/// Those that count, without the ones in `without`.
pub(super) fn tokens_of(node: &SyntaxNode, without: Option<&SyntaxNode>) -> impl Iterator<Item = SyntaxToken> {
    let mut walk = node.preorder_with_tokens();
    std::iter::from_fn(move || {
        loop {
            match walk.next()? {
                WalkEvent::Enter(NodeOrToken::Node(node)) if without == Some(&node) => walk.skip_subtree(),
                WalkEvent::Enter(NodeOrToken::Token(token)) if counts(&token) => return Some(token),
                _ => {}
            }
        }
    })
}

pub(super) fn hash_token(token: &SyntaxToken, to: &mut FxHasher) {
    if counts(token) {
        (token.kind(), token.text()).hash(to);
    }
}

fn counts(token: &SyntaxToken) -> bool {
    !matches!(token.kind(), SyntaxKind::WHITESPACE | SyntaxKind::COMMENT) && !is_doc_for_people(token)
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

pub(super) fn hash_of(work: impl FnOnce(&mut FxHasher)) -> u64 {
    let mut hash = FxHasher::default();
    work(&mut hash);
    hash.finish()
}
