//! What rust-analyzer's trait solver remembers on each thread.

use hir_ty::db::HirDatabase;
use hir_ty::next_solver::clear_tls_solver_cache;

/// Forgets what the solver worked out on this thread. Call it right before a
/// query that asks the solver and is kept from one edit to the next.
///
/// Needed because the solver's answers don't say what they were made from: a
/// query that gets one of them is not made again when an edit changes it. Two
/// functions both used `<Ship as Shape>::Out`; after `type Out = u8` became
/// `u32`, only the one that had asked first knew, and the other one gave `u8`'s
/// one byte to a function that writes four.
///
/// A query inside of another one is not covered: it can still get an answer
/// that the outer one asked for.
pub fn forget_solved(db: &dyn HirDatabase) {
    clear_tls_solver_cache();
    // Whoever has asked already on this thread takes for granted that the
    // solver's memory is of this database.
    hir_ty::attach_db(db, || ());
}
