//! What rust-analyzer finds wrong with the types in a body.
//!
//! Needed because steps can be made of many such bodies all the same, and the
//! program would stop where it gets to one: a `{:?}` of a type without `Debug`. As
//! a mistake the change waits until the source compiles.

use hir_def::hir::{Array, Expr, ExprId, Statement};
use hir_def::src::HasSource;
use hir_def::{ExpressionStoreOwnerId, FunctionId, HasModule, Lookup};
use hir_ide::display::{DisplayTarget, HirDisplay};
use hir_ty::db::signature_anon_consts_and_diagnostics;
use hir_ty::next_solver::{DbInterner, TraitPredicate, Ty};
use hir_ty::solver_errors::{SolverDiagnostic, SolverDiagnosticKind};
use hir_ty::{InferenceDiagnostic, PathLoweringDiagnostic, TyLoweringDiagnostic};
use syntax::ast::{self, AstNode};
use syntax::{SyntaxKind, SyntaxNode, WalkEvent};

use super::{Builder, Done};
use crate::refusal::{Refusal, lacks_trait, other_argument_count};
use crate::steps::Span;

/// The module that Rinko writes itself, to carry the program's values over to
/// changed types. It reads private fields too.
pub const WRITTEN_MODULE: &str = "rinko_old";

impl<'db> Builder<'db> {
    /// A type error in someone else's crate is rust-analyzer's own: rustc has
    /// compiled that crate. The steps are right all the same where every type
    /// in them is known, and `finish` looks at that.
    pub(super) fn refuse_errors(&mut self) -> Done<()> {
        if self.infer.is_erroneous() {
            return Err(self.mistake("no types can be worked out"));
        }
        if !self.is_local_crate {
            return Ok(());
        }
        if let Some((at, what)) = self.wrong_text() {
            return Err(Refusal::mistake(what, self.spans.of_expr(at)));
        }
        if let Some((at, what)) = self.too_large_number() {
            return Err(Refusal::mistake(what, self.spans.of_expr(at)));
        }
        if let ExpressionStoreOwnerId::Body(of) = self.store_owner
            && signature_anon_consts_and_diagnostics(self.db, of.generic_def(self.db)).iter().any(|(_, found)| found.iter().any(is_mistake_in_type))
        {
            return Err(Refusal::mistake("a type error in the first line of this function", Span::default()));
        }
        let infer = self.infer;
        let is_written: bool = self.store_owner.module(self.db).name(self.db).is_some_and(|name| name.as_str() == WRITTEN_MODULE);
        let all: Vec<(Option<Span>, String)> = infer.diagnostics().iter().filter(|one| is_mistake(one) && !(is_written && is_private(one))).filter_map(|one| self.told(one)).collect();
        // The first in the source, and before those that have no place.
        let first = all.into_iter().min_by_key(|(at, _)| at.map_or(u32::MAX, |at| at.start));
        first.map_or(Ok(()), |(at, what)| Err(Refusal::mistake(what, at.unwrap_or_default())))
    }

    /// Where it is, and what. `project::mistakes` says it better, but for one in
    /// code that a macro of `std` wrote. `None`: rustc finds nothing wrong with it.
    fn told(&mut self, one: &'db InferenceDiagnostic) -> Option<(Option<Span>, String)> {
        Some(match one {
            InferenceDiagnostic::MismatchedArgCount { call_expr, expected, found, .. } => (Some(self.spans.of_expr(*call_expr)), other_argument_count(*expected, *found)),
            InferenceDiagnostic::SolverDiagnostic(SolverDiagnostic { span, kind: SolverDiagnosticKind::TraitUnimplemented { trait_predicate, .. } }) => {
                let at: Option<Span> = match span {
                    hir_ty::Span::ExprId(id) => Some(self.spans.of_expr(*id)),
                    hir_ty::Span::PatId(id) => Some(self.spans.of_pat(*id)),
                    _ => None,
                };
                let wanted: TraitPredicate<'db> = trait_predicate.get(DbInterner::new_no_crate(self.db));
                let wanted: String = wanted.display(self.db, self.display_target()).to_string();
                // `show(0.5)` with `fn show(share: impl Into<f32>)`: rustc takes the
                // number for an `f32`.
                if wanted == "f32: From<f64>" {
                    return None;
                }
                (at, lacks_trait(&wanted))
            }
            // `panic!("{name}")` before edition 2021 names nothing. One that is in
            // use is refused where it is read.
            InferenceDiagnostic::UnresolvedIdent { id } if id.as_expr().is_some_and(|id| !self.spans.has_place(id)) && self.panics_with_text().next().is_some() => return None,
            InferenceDiagnostic::TypeMismatch { node, .. } => (node.as_expr().map(|id| self.spans.of_expr(id)), "a type error".to_string()),
            _ => (None, "a type error".to_string()),
        })
    }

    /// A function with a macro in it that is not there, on a line of its own.
    ///
    /// Needed because rust-analyzer leaves such a line out and does not say so: the
    /// program would go on after a `bail!("no file");` without its `use`.
    pub(super) fn refuse_lost_macros(&mut self, function: FunctionId) -> Done<()> {
        let source = function.lookup(self.db).source(self.db);
        if !self.is_local_crate || source.file_id.is_macro() {
            return Ok(());
        }
        let mut walk = source.value.syntax().preorder();
        while let Some(event) = walk.next() {
            let WalkEvent::Enter(node) = event else { continue };
            if node != *source.value.syntax() && is_apart(&node) {
                walk.skip_subtree();
                continue;
            }
            let Some(call) = ast::MacroCall::cast(node) else { continue };
            let is_line: bool = call.syntax().parent().and_then(|call| call.parent()).is_some_and(|line| matches!(line.kind(), SyntaxKind::EXPR_STMT | SyntaxKind::STMT_LIST));
            if is_line && !self.spans.has_macro_call(source.file_id, &call) {
                let name: String = call.path().map(|path| path.to_string()).unwrap_or_default();
                return Err(Refusal::mistake(format!("unresolved macro `{name}!`"), self.spans.at(call.syntax().text_range().start())));
            }
        }
        Ok(())
    }

    /// A `format!` with another number of arguments than its text has `{}`: where,
    /// and what is wrong.
    ///
    /// Needed because rust-analyzer finds nothing wrong with `format!("{}")`, and the
    /// program would read an argument that is not there.
    fn wrong_text(&self) -> Option<(ExprId, &'static str)> {
        let mut lacks_argument: bool = false;
        for (id, expr) in self.store.exprs() {
            match expr {
                // What it writes for an argument that is not there, before the
                // expression that stands for the `format!`.
                Expr::Field { name, .. } => lacks_argument |= name.as_tuple_index() == Some(usize::MAX),
                Expr::Array(Array::ElementList { elements }) => lacks_argument |= elements.is_empty() && !self.spans.has_place(id),
                Expr::Block { statements, .. } if self.spans.is_text(id) => {
                    if std::mem::take(&mut lacks_argument) && !self.is_panic_with_text(id) {
                        return Some((id, "a `{}` in this text has no argument"));
                    }
                    let unused = statements.iter().find_map(|one| if let Statement::Expr { expr, .. } = one { Some(*expr) } else { None });
                    if let Some(unused) = unused {
                        return Some((unused, "argument never used"));
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Whether `text` is that of a `panic!("{}")` before edition 2021, where the
    /// braces are a part of it (`panic_with_text`).
    fn is_panic_with_text(&self, text: ExprId) -> bool {
        self.panics_with_text().any(|args| args.contains(&text))
    }

    /// The arguments of each such call.
    fn panics_with_text(&self) -> impl Iterator<Item = &'db [ExprId]> {
        self.store.exprs().filter_map(|(id, expr)| match expr {
            Expr::Call { args, .. } if !args.is_empty() && self.panic_with_text(id, args).is_some() => Some(&args[..]),
            _ => None,
        })
    }

    pub(super) fn shown_type(&self, ty: Ty<'db>) -> String {
        ty.display(self.db, self.display_target()).to_string()
    }

    fn display_target(&self) -> DisplayTarget {
        DisplayTarget::from_crate(self.db, self.store_owner.krate(self.db))
    }
}

/// Whether code in a function is not part of it, or not of each program.
fn is_apart(node: &SyntaxNode) -> bool {
    let is_item: bool = ast::Item::can_cast(node.kind()) && node.kind() != SyntaxKind::MACRO_CALL;
    is_item || node.children().any(|child| child.kind() == SyntaxKind::ATTR && child.text().to_string().contains("cfg"))
}

/// Whether what is wrong is that others can't use it here.
fn is_private(one: &InferenceDiagnostic) -> bool {
    matches!(one, InferenceDiagnostic::PrivateField { .. } | InferenceDiagnostic::NoSuchField { private: Some(_), .. })
}

fn is_mistake(one: &InferenceDiagnostic) -> bool {
    match one {
        // rust-analyzer finds this one in programs that compile: `Self` as a
        // pattern.
        InferenceDiagnostic::InvalidPatPathRes { .. } => false,
        InferenceDiagnostic::TyDiagnostic { diag } => is_mistake_in_type(diag),
        InferenceDiagnostic::PathDiagnostic { diag, .. } => is_mistake_in_path(diag),
        _ => true,
    }
}

fn is_mistake_in_type(one: &TyLoweringDiagnostic) -> bool {
    match one {
        TyLoweringDiagnostic::PathDiagnostic { diag, .. } => is_mistake_in_path(diag),
        TyLoweringDiagnostic::InferVarsNotAllowed { .. } => true,
    }
}

fn is_mistake_in_path(one: &PathLoweringDiagnostic) -> bool {
    !matches!(one, PathLoweringDiagnostic::ElidedLifetimesInPath { hard_error: false, .. })
}
