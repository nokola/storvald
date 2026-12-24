//! What an edit of a file can have changed.
//!
//! Most edits are inside of one function's body. Then that function is made
//! again and nothing else: no other function's code depends on it. Any other
//! edit (a field, a parameter, an `impl`, a constant) can reach anything.

use std::hash::{Hash, Hasher};

use rustc_hash::FxHasher;
use syntax::ast::{self, AstNode, HasName};
use syntax::{NodeOrToken, SourceFile, SyntaxKind, SyntaxNode, WalkEvent};

/// A file in short: enough to tell what an edit changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Digest {
    /// Of everything but the functions' bodies, white space and comments.
    outside: u64,
    /// Of each function's body, in the order of the source.
    bodies: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changed {
    Nothing,
    /// These functions' bodies, by their place in `functions`.
    Bodies(Vec<usize>),
    Anything,
}

impl Digest {
    pub fn of(file: &SourceFile) -> Digest {
        let mut outside = FxHasher::default();
        let mut bodies: Vec<u64> = Vec::new();
        let mut walk = file.syntax().preorder_with_tokens();
        while let Some(event) = walk.next() {
            let WalkEvent::Enter(element) = event else { continue };
            match element {
                NodeOrToken::Node(node) => {
                    node.kind().hash(&mut outside);
                    if is_body(&node) {
                        let mut body = FxHasher::default();
                        node.text().for_each_chunk(|part| part.hash(&mut body));
                        bodies.push(body.finish());
                        walk.skip_subtree();
                    }
                }
                NodeOrToken::Token(token) if matches!(token.kind(), SyntaxKind::WHITESPACE | SyntaxKind::COMMENT) => {}
                NodeOrToken::Token(token) => (token.kind(), token.text()).hash(&mut outside),
            }
        }
        Digest { outside: outside.finish(), bodies }
    }

    /// What is different in `new`, whose text `file` is.
    pub fn changed(&self, new: &Digest, file: &SourceFile) -> Changed {
        if self.outside != new.outside || self.bodies.len() != new.bodies.len() {
            return Changed::Anything;
        }
        let changed: Vec<usize> = (0..new.bodies.len()).filter(|&at| self.bodies[at] != new.bodies[at]).collect();
        let functions: Vec<ast::Fn> = functions(file);
        match changed.is_empty() {
            true => Changed::Nothing,
            false if changed.iter().any(|&at| shapes_others(&functions[at])) => Changed::Anything,
            false => Changed::Bodies(changed),
        }
    }
}

/// The functions with a body, in the order of the source, without those
/// inside of another's body.
pub fn functions(file: &SourceFile) -> Vec<ast::Fn> {
    let mut found: Vec<ast::Fn> = Vec::new();
    let mut walk = file.syntax().preorder();
    while let Some(event) = walk.next() {
        if let WalkEvent::Enter(node) = event
            && is_body(&node)
        {
            found.extend(node.parent().and_then(ast::Fn::cast));
            walk.skip_subtree();
        }
    }
    found
}

/// Whether the function encloses the place `at`, a byte offset. For its name:
/// `functions(file).iter().find(|it| has(it, at))`.
pub fn has(function: &ast::Fn, at: u32) -> bool {
    function.syntax().text_range().contains(at.into())
}

pub fn name_of(function: &ast::Fn) -> String {
    function.name().map(|name| name.text().to_string()).unwrap_or_default()
}

fn is_body(node: &SyntaxNode) -> bool {
    node.kind() == SyntaxKind::BLOCK_EXPR && node.parent().is_some_and(|parent| parent.kind() == SyntaxKind::FN)
}

/// Whether other functions can see what is in this one's body: a `const fn`
/// gives constants and lengths of arrays their value, an `impl Trait` it
/// returns is a type others use, and so are types declared inside.
fn shapes_others(function: &ast::Fn) -> bool {
    let returns_hidden: bool = function.ret_type().is_some_and(|it| it.syntax().descendants().any(|node| node.kind() == SyntaxKind::IMPL_TRAIT_TYPE));
    let has_items = || function.body().is_some_and(|body| body.syntax().descendants().any(|node| ast::Item::can_cast(node.kind()) && node.kind() != SyntaxKind::MACRO_CALL && node.kind() != SyntaxKind::USE));
    function.const_token().is_some() || function.async_token().is_some() || returns_hidden || has_items()
}

#[cfg(test)]
mod tests {
    use syntax::Edition;

    use super::*;

    fn changed(old: &str, new: &str) -> Changed {
        let parse = |text: &str| SourceFile::parse(text, Edition::Edition2024).tree();
        let new: SourceFile = parse(new);
        Digest::of(&parse(old)).changed(&Digest::of(&new), &new)
    }

    const GAME: &str = "struct Game { score: u32 }\nimpl Game {\n    fn add(&mut self) { self.score += 1; }\n    const fn size() -> usize { 4 }\n}\nfn all() -> impl Iterator<Item = u32> { 0..4 }\n";

    #[test]
    fn an_edit_in_a_body_changes_that_function_alone() {
        assert_eq!(changed(GAME, &GAME.replace("+= 1", "+= 2")), Changed::Bodies(vec![0]));
        assert_eq!(changed(GAME, GAME), Changed::Nothing);
    }

    #[test]
    fn a_comment_or_a_blank_line_changes_nothing() {
        assert_eq!(changed(GAME, &GAME.replace("impl Game {", "// The rules.\n\nimpl Game {")), Changed::Nothing);
    }

    #[test]
    fn a_field_a_signature_or_what_others_see_of_a_body_can_change_anything() {
        assert_eq!(changed(GAME, &GAME.replace("score: u32", "score: u64")), Changed::Anything);
        assert_eq!(changed(GAME, &GAME.replace("&mut self", "&mut self, by: u32")), Changed::Anything);
        assert_eq!(changed(GAME, &GAME.replace("{ 4 }", "{ 8 }")), Changed::Anything);
        assert_eq!(changed(GAME, &GAME.replace("0..4", "0..8")), Changed::Anything);
        assert_eq!(changed(GAME, &GAME.replace("self.score += 1;", "struct Step(u32); self.score += Step(1).0;")), Changed::Anything);
        assert_eq!(changed(GAME, &GAME.replace("fn all", "fn one() {}\nfn all")), Changed::Anything);
    }
}
