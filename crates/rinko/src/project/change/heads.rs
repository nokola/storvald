//! What has to do with a name outside of the bodies of functions.

use std::collections::BTreeSet;

use syntax::ast::{self, HasName};
use syntax::{AstNode, SourceFile, SyntaxKind};

use super::parts::{Parts, is_of_trait, is_only_named, plain, tokens_outside};
use super::users::has_around;
use super::These;

impl These {
    /// What has one of these names in its own head, where they stand for something
    /// else now: a function's parameters, the type of a constant, the fields of a
    /// type. `None`: something else has one, such as an `impl`.
    pub fn of_heads(names: &BTreeSet<String>, parts: &Parts, file: &SourceFile) -> Option<These> {
        let mut these = These::default();
        for token in tokens_outside(file).filter(|token| names.contains(plain(token.text()))) {
            if has_around(&token, SyntaxKind::ATTR) {
                return None;
            }
            match token.parent_ancestors().find_map(ast::Item::cast)? {
                ast::Item::Fn(function) => these.add_function(&function, parts)?,
                ast::Item::Const(constant) => {
                    these.constants.push(place_of(&constant, &parts.constants)?);
                    these.names.insert(name_of(&constant)?);
                }
                item => {
                    let ty: ast::Adt = ast::Adt::cast(item.syntax().clone())?;
                    these.types.push(place_of(&ty, &parts.types)?);
                    these.type_names.insert(name_of(&ty)?);
                }
            }
        }
        Some(these)
    }

    fn add_function(&mut self, function: &ast::Fn, parts: &Parts) -> Option<()> {
        let name: String = name_of(function).filter(|_| is_only_named(function))?;
        self.functions.push(place_of(function, &parts.functions)?);
        if is_of_trait(function.syntax()) {
            self.trait_names.insert(name.clone());
            self.method_names.insert(name);
        } else if function.const_token().is_some() {
            self.names.insert(name);
        } else {
            self.function_names.insert(name);
        }
        Some(())
    }
}

fn name_of(item: &impl HasName) -> Option<String> {
    Some(plain(item.name()?.text()).to_string())
}

fn place_of<T: PartialEq>(one: &T, all: &[T]) -> Option<usize> {
    all.iter().position(|other| other == one)
}
