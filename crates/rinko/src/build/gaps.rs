//! What a `match` or a `let` has no code for: `Handler::Saved` in one that
//! knows only `Handler::Opened`.
//!
//! rustc refuses such a program. Rinko runs it until a value comes that has no
//! code: a person who has just given an enum one more variant sees at once what
//! the rest of their change does.

use hir_def::expr_store::ExpressionStore;
use hir_def::hir::{Expr, ExprId, Pat, PatId};
use hir_def::signatures::EnumSignature;
use hir_def::{AdtId, DefWithBodyId, EnumId};
use hir_ide::diagnostics::BodyValidationDiagnostic;
use hir_ty::db::HirDatabase;
use hir_ty::{InferBodyId, InferenceResult};

/// The `match`, or the pattern of the `let`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Taker {
    Match(ExprId),
    Let(PatId),
}

/// All in a body and its closures, each with what to tell the person.
pub(super) fn gaps_in<'db>(db: &'db dyn HirDatabase, owner: InferBodyId<'db>, store: &ExpressionStore) -> Vec<(Taker, Box<str>)> {
    let InferBodyId::DefWithBodyId(owner) = owner else { return Vec::new() };
    let takes_all = |pat: &Pat| matches!(pat, Pat::Missing | Pat::Wild | Pat::Bind { .. } | Pat::Tuple { .. } | Pat::Ref { .. });
    if store.pats().all(|(_, pat)| takes_all(pat)) && !store.exprs().any(|(_, expr)| matches!(expr, Expr::Match { .. })) {
        return Vec::new();
    }
    let found = BodyValidationDiagnostic::collect(db, owner, false).into_iter().filter_map(|one| match one {
        BodyValidationDiagnostic::MissingMatchArms { match_expr, uncovered_patterns } => Some((Taker::Match(match_expr), with_enum(db, enum_of(db, owner, store, match_expr), &uncovered_patterns))),
        BodyValidationDiagnostic::NonExhaustiveLet { pat, uncovered_patterns } => Some((Taker::Let(pat), uncovered_patterns)),
        _ => None,
    });
    // "`Saved` not covered", and "type `u32` is non-empty" of a `match` with
    // nothing in it.
    found.map(|(taker, said)| (taker, format!("no code for {} yet", said.strip_suffix(" not covered").unwrap_or("any value")).into())).collect()
}

/// The enum that the `match` is about, by value or behind references.
fn enum_of(db: &dyn HirDatabase, owner: DefWithBodyId, store: &ExpressionStore, id: ExprId) -> Option<EnumId> {
    let Expr::Match { expr, .. } = store[id] else { return None };
    match InferenceResult::of(db, owner).expr_ty(expr).strip_references().as_adt()?.0 {
        AdtId::EnumId(of) => Some(of),
        _ => None,
    }
}

/// `said`, with "`Handler::Saved`" for "`Saved`": as a person writes it.
fn with_enum(db: &dyn HirDatabase, of: Option<EnumId>, said: &str) -> String {
    let Some(of) = of else { return said.to_string() };
    let name = EnumSignature::of(db, of).name.as_str();
    // Nobody writes theirs with a path.
    if matches!(name, "Option" | "Result") {
        return said.to_string();
    }
    let variants = &of.enum_variants(db).variants;
    let in_code = |part: &str| {
        // "&Saved" of one behind a reference.
        let (before, part): (&str, &str) = part.split_at(part.len() - part.trim_start_matches('&').len());
        let word: &str = part.split(|letter: char| !letter.is_alphanumeric() && letter != '_').next().unwrap_or_default();
        if variants.keys().any(|variant| variant.as_str() == word) { format!("{before}{name}::{part}") } else { format!("{before}{part}") }
    };
    said.split('`').enumerate().map(|(at, part)| if at % 2 == 1 { in_code(part) } else { part.to_string() }).collect::<Vec<String>>().join("`")
}
