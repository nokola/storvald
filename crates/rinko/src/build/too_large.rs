//! A number in the source that its type can't hold: `300` for a `u8`.
//!
//! Needed because rust-analyzer does not look, and the program would go on with
//! what is left of the number.

use base_db::FileId;
use hir_def::HasModule;
use hir_def::hir::{Expr, ExprId, Literal, UnaryOp};
use hir_ty::next_solver::TyKind;
use rustc_type_ir::inherent::IntoKind;

use super::Builder;
use crate::world::start_of;

/// The rule of rustc that finds them. Source can turn it off.
const RULE: &str = "overflowing_literals";

impl<'db> Builder<'db> {
    /// The first one, and what is wrong.
    pub(super) fn too_large_number(&self) -> Option<(ExprId, String)> {
        let found = self.store.exprs().find_map(|(id, expr)| if let Expr::Literal(number) = expr { Some((id, self.told_if_too_large(id, number)?)) } else { None });
        found.filter(|_| !self.is_rule_named())
    }

    fn told_if_too_large(&self, id: ExprId, number: &Literal) -> Option<String> {
        let (size, is_negative): (u128, bool) = match *number {
            Literal::Int(value, _) => (value.unsigned_abs(), value < 0),
            Literal::Uint(value, _) => (value, false),
            _ => return None,
        };
        // Every type holds it. Most numbers are of these.
        if size <= 127 {
            return None;
        }
        let ty = self.infer.expr_ty(id);
        let largest: u128 = match ty.kind() {
            TyKind::Uint(_) => self.types.cut(u128::MAX, ty),
            TyKind::Int(_) => self.types.cut(u128::MAX, ty) >> 1,
            _ => return None,
        };
        // `-128` is an `i8`, and `128` is not.
        let is_negative: bool = is_negative || self.store.exprs().any(|(_, expr)| matches!(expr, Expr::UnaryOp { expr, op: UnaryOp::Neg } if *expr == id));
        let most: u128 = if is_negative && matches!(ty.kind(), TyKind::Int(_)) { largest + 1 } else { largest };
        (size > most).then(|| format!("{}{size} doesn't fit into `{}`", if is_negative { "-" } else { "" }, self.shown_type(ty)))
    }

    /// Whether the file, or the first one of its crate, names the rule: then it is
    /// off for some of the source, as a rule.
    fn is_rule_named(&self) -> bool {
        let files: [FileId; 2] = [start_of(self.db, self.store_owner).0, self.store_owner.krate(self.db).data(self.db).root_file_id];
        files.iter().any(|file| self.db.file_text(*file).text(self.db).contains(RULE))
    }
}
