//! Where in the file an expression is, and which edition's rules it follows.

use hir_def::expr_store::ExpressionStoreSourceMap;
use hir_def::hir::{ExprId, PatId};
use hir_expand::{HirFileId, MacroCallId};
use hir_ty::db::HirDatabase;
use rustc_hash::FxHashMap;
use span::{Edition, SyntaxContext, TextSize};
use syntax::ast::{self, AstNode};

use crate::steps::Span;

/// Finds places in the source. Remembers the one it was asked last: most steps
/// of an expression come from one place.
pub struct Spans<'db> {
    db: &'db dyn HirDatabase,
    source_map: &'db ExpressionStoreSourceMap,
    /// The edition of the function's own crate.
    edition: Edition,
    last: Option<(ExprId, Span)>,
    macro_calls: FxHashMap<MacroCallId, Span>,
}

impl<'db> Spans<'db> {
    pub fn new(db: &'db dyn HirDatabase, source_map: &'db ExpressionStoreSourceMap, edition: Edition) -> Spans<'db> {
        Spans { db, source_map, edition, last: None, macro_calls: FxHashMap::default() }
    }

    /// Whether the source has this expression. One that rust-analyzer added,
    /// such as the `match` of a `?`, can lack a place of its own.
    pub fn has_place(&self, expr: ExprId) -> bool {
        self.source_map.expr_syntax(expr).is_ok()
    }

    /// The macro whose result an expression is part of.
    pub fn macro_call(&self, expr: ExprId) -> Option<MacroCallId> {
        self.source_map.expr_syntax(expr).ok()?.file_id.macro_file()
    }

    pub fn of_expr(&mut self, expr: ExprId) -> Span {
        if let Some((last, span)) = self.last
            && last == expr
        {
            return span;
        }
        let span: Span = match self.source_map.expr_syntax(expr) {
            Ok(source) => self.in_file(source.file_id, source.value.syntax_node_ptr().text_range().start()),
            Err(_) => Span::default(),
        };
        self.last = Some((expr, span));
        span
    }

    /// Where a method's name is: what a panic in `a\n.b()\n.unwrap()` names.
    pub fn of_method_name(&mut self, call: ExprId) -> Span {
        let Ok(source) = self.source_map.expr_syntax(call) else { return self.of_expr(call) };
        if source.file_id.is_macro() {
            return self.of_expr(call);
        }
        let root = source.file_syntax(self.db);
        let node = source.value.syntax_node_ptr().to_node(&root);
        match ast::MethodCallExpr::cast(node).and_then(|call| call.name_ref()) {
            Some(name) => Span { start: name.syntax().text_range().start().into() },
            None => self.of_expr(call),
        }
    }

    /// The edition whose rules an expression follows: a macro's own, for code
    /// the macro wrote.
    pub fn edition(&self, expr: ExprId) -> Edition {
        match self.source_map.expr_syntax(expr) {
            Ok(source) => match source.file_id {
                HirFileId::FileId(_) => self.edition,
                HirFileId::MacroFile(file) => {
                    let start: TextSize = source.value.syntax_node_ptr().text_range().start();
                    file.expansion_span_map(self.db).span_at(start).ctx.edition(self.db)
                }
            },
            Err(_) => self.edition,
        }
    }

    /// Whether a `let` is a `super let`: `pin!` and others in `std` use it so
    /// that what they make lives longer than their own block.
    ///
    /// rust-analyzer reads it as a plain `let`. `format_args!` it writes itself,
    /// with no source for the pattern.
    pub fn is_super_let(&self, pat: PatId, has_type: bool) -> bool {
        let Ok(source) = self.source_map.pat_syntax(pat) else { return !has_type };
        // Nothing but a macro of `std` can have one.
        if !source.file_id.is_macro() {
            return false;
        }
        let root = source.file_syntax(self.db);
        let node = source.value.syntax_node_ptr().to_node(&root);
        node.ancestors().find_map(ast::LetStmt::cast).is_some_and(|statement| statement.super_token().is_some())
    }

    fn in_file(&mut self, file: HirFileId, start: TextSize) -> Span {
        let HirFileId::MacroFile(call) = file else { return Span { start: start.into() } };
        let (range, context) = hir_expand::span_for_offset(self.db, call.expansion_span_map(self.db), start);
        // The person wrote this part, and the macro only passed it on.
        if SyntaxContext::is_root(context) {
            return Span { start: range.range.start().into() };
        }
        let db = self.db;
        *self.macro_calls.entry(call).or_insert_with(|| {
            let place = call.loc(db).kind.original_call_range_with_input(db);
            Span { start: place.range.start().into() }
        })
    }
}
