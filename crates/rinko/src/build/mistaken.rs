//! What rust-analyzer finds wrong with the types in a body.
//!
//! Needed because steps can be made of many such bodies all the same, and the
//! program would stop where it gets to one: a `{:?}` of a type without `Debug`. As
//! a mistake the change waits until the source compiles.

use hir_def::hir::{Array, Expr, ExprId, Statement};
use hir_def::nameres::crate_def_map;
use hir_def::src::HasSource;
use hir_def::{ExpressionStoreOwnerId, FunctionId, HasModule, Lookup, TraitId};
use hir_expand::{ExpandErrorKind, HirFileId, MacroCallId};
use hir_ide::display::{DisplayTarget, HirDisplay};
use hir_ty::db::{HirDatabase, signature_anon_consts_and_diagnostics};
use hir_ty::next_solver::{DbInterner, TraitPredicate, Ty};
use hir_ty::solver_errors::{SolverDiagnostic, SolverDiagnosticKind};
use hir_ty::{InferenceDiagnostic, PathLoweringDiagnostic, TyLoweringDiagnostic};
use syntax::ast::{self, AstNode};
use syntax::{SyntaxKind, SyntaxNode, WalkEvent};

use super::{Builder, Done};
use crate::refusal::{Refusal, cut, lacks_trait, other_argument_count};
use crate::steps::Span;

/// The module that Rinko writes itself, to carry the program's values over to
/// changed types. It reads private fields too.
pub const WRITTEN_MODULE: &str = "rinko_old";

/// rust-analyzer says this of a `#![allow(…)]` in a block that a macro of `std` wrote.
/// rustc takes it there.
const INNER_ATTRIBUTE: &str = "A block in this position cannot accept inner attributes";

/// Why a macro writes nothing: it has no rule for what it is given, or calls itself
/// without end.
///
/// Needed because rust-analyzer goes on as if such a macro wrote nothing. `deepest`: the
/// crate's recursion limit.
pub fn wrong_in_macro(db: &dyn HirDatabase, call: MacroCallId, deepest: u32) -> Option<String> {
    if HirFileId::from(call).macro_expansion_depth(db) > deepest {
        return text_of_macro(db, &ExpandErrorKind::RecursionOverflow);
    }
    // One in what it wrote does not count: rust-analyzer can't read
    // `offset_of!(Row, 0.1 .1)`.
    text_of_macro(db, call.parse_macro_expansion_error(db)?.err?.kind())
}

/// `None`: rust-analyzer was told not to expand it.
pub fn text_of_macro(db: &dyn HirDatabase, why: &ExpandErrorKind) -> Option<String> {
    if let ExpandErrorKind::RecursionOverflow = why {
        return Some("this macro calls itself without end".to_string());
    }
    let why = why.render_to_string(db);
    why.error.then_some(why.message)
}

impl<'db> Builder<'db> {
    /// Refuses a body in which something is wrong.
    pub(super) fn refuse_errors(&mut self) -> Done<()> {
        if self.infer.is_erroneous() {
            return Err(self.mistake("no types can be worked out"));
        }
        if !self.is_local_crate {
            return self.refuse_misread();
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
        let first = first.map(|(at, what)| (at.unwrap_or_default(), what)).or_else(|| self.wrong_macro());
        first.map_or(Ok(()), |(at, what)| Err(Refusal::mistake(what, at)))
    }

    fn wrong_macro(&self) -> Option<(Span, String)> {
        let db = self.db;
        let deepest: u32 = crate_def_map(db, self.store_owner.krate(db)).recursion_limit();
        self.spans.macro_calls().find_map(|call| Some((self.spans.of_macro(call), wrong_in_macro(db, call, deepest)?)))
    }

    /// Refuses a library's body that rust-analyzer finds something wrong in.
    ///
    /// rustc has compiled it, so rust-analyzer reads it wrong. Needed because that can
    /// be code of another meaning: `1 as u32` for a macro's `1 as $bits << 24`.
    fn refuse_misread(&mut self) -> Done<()> {
        let (db, infer) = (self.db, self.infer);
        // It asks for the size of a `T: MetaSized` of `std` too, which changes nothing.
        let sized: Option<TraitId> = self.types.interner().lang_items().Sized;
        let is_wrong = |one: &&InferenceDiagnostic| is_mistake(one) && !(sized.is_some() && trait_it_lacks(db, one) == sized);
        let of_types = infer.diagnostics().iter().filter(is_wrong).find_map(|one| self.told(one));
        let found = of_types.or_else(|| Some((None, self.spans.macro_calls().find_map(|call| syntax_error(db, call.into()))?)));
        found.map_or(Ok(()), |(at, what)| Err(self.mistake_at(what, at.unwrap_or_default())))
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
        self.refuse_lost_in(source.file_id, source.value.syntax())?;
        // `assert!({ bail!("no file"); true })`: in what another macro is given.
        self.spans.macro_calls().map(HirFileId::from).try_for_each(|file| self.refuse_lost_in(file, &file.parse_or_expand(self.db)))
    }

    fn refuse_lost_in(&self, file: HirFileId, code: &SyntaxNode) -> Done<()> {
        let mut walk = code.preorder();
        while let Some(event) = walk.next() {
            let WalkEvent::Enter(node) = event else { continue };
            if node != *code && is_apart(&node) {
                walk.skip_subtree();
                continue;
            }
            let Some(call) = ast::MacroCall::cast(node) else { continue };
            let is_line: bool = call.syntax().parent().and_then(|call| call.parent()).is_some_and(|line| matches!(line.kind(), SyntaxKind::EXPR_STMT | SyntaxKind::STMT_LIST | SyntaxKind::MACRO_STMTS));
            if is_line
                && !self.spans.has_macro_call(file, &call)
                && let Some(at) = self.spans.written_by_person(file, call.syntax().text_range().start())
            {
                let name: String = call.path().map(|path| path.to_string()).unwrap_or_default();
                return Err(self.mistake_at(format!("unresolved macro `{name}!`"), at));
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
        cut(&ty.display(self.db, self.display_target()).to_string())
    }

    fn display_target(&self) -> DisplayTarget {
        DisplayTarget::from_crate(self.db, self.store_owner.krate(self.db))
    }
}

/// In what a macro wrote.
fn syntax_error(db: &dyn HirDatabase, file: HirFileId) -> Option<String> {
    let found = file.macro_file()?.parse_macro_expansion_error(db)?;
    let of_text = found.value.iter().map(|one| one.to_string()).find(|one| one != INNER_ATTRIBUTE);
    of_text.or_else(|| found.err.map(|why| why.render_to_string(db).message))
}

fn trait_it_lacks(db: &dyn HirDatabase, one: &InferenceDiagnostic) -> Option<TraitId> {
    let InferenceDiagnostic::SolverDiagnostic(SolverDiagnostic { kind: SolverDiagnosticKind::TraitUnimplemented { trait_predicate, .. }, .. }) = one else { return None };
    Some(trait_predicate.get(DbInterner::new_no_crate(db)).trait_ref.def_id.0)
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
