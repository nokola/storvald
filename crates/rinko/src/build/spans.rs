//! Where in the file an expression is, and which edition's rules it follows.

use hir_def::expr_store::ExpressionStoreSourceMap;
use hir_def::hir::{ExprId, PatId};
use hir_expand::{FileRange, HirFileId, MacroCallId, MacroCallKind};
use hir_ty::db::HirDatabase;
use rustc_hash::FxHashMap;
use span::{Edition, SyntaxContext, TextRange, TextSize};
use syntax::ast::{self, AstNode};

use crate::steps::Span;
use crate::world::{Location, location_in};

/// Finds places in the source. Remembers the one it was asked last: most steps
/// of an expression come from one place.
pub struct Spans<'db> {
    db: &'db dyn HirDatabase,
    source_map: &'db ExpressionStoreSourceMap,
    /// The edition of the function's own crate.
    pub edition: Edition,
    last: Option<(ExprId, Span)>,
    macros: FxHashMap<MacroCallId, Span>,
}

impl<'db> Spans<'db> {
    pub fn new(db: &'db dyn HirDatabase, source_map: &'db ExpressionStoreSourceMap, edition: Edition) -> Spans<'db> {
        Spans { db, source_map, edition, last: None, macros: FxHashMap::default() }
    }

    /// The line of a place in the file that `expr` is in.
    pub fn line_of(&self, expr: ExprId, span: Span) -> u32 {
        let file = self.source_map.expr_syntax(expr).ok().map(|source| source.file_id.original_file(self.db).file_id(self.db));
        file.map_or(0, |file| location_in(self.db, file, span.start).line)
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

    /// Where a method's name is, or the `[` of an index: what a panic in
    /// `a\n.b()\n.unwrap()` or in `list[9]` names.
    pub fn of_name(&mut self, call: ExprId) -> Span {
        let Ok(source) = self.source_map.expr_syntax(call) else { return self.of_expr(call) };
        if source.file_id.is_macro() {
            return self.of_expr(call);
        }
        let root = source.file_syntax(self.db);
        let node = source.value.syntax_node_ptr().to_node(&root);
        let range: Option<TextRange> = match ast::Expr::cast(node) {
            Some(ast::Expr::MethodCallExpr(call)) => call.name_ref().map(|name| name.syntax().text_range()),
            Some(ast::Expr::IndexExpr(index)) => index.l_brack_token().map(|bracket| bracket.text_range()),
            _ => None,
        };
        range.map_or_else(|| self.of_expr(call), |range| Span { start: range.start().into() })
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
        // A person wrote this part, and the macro only passed it on.
        let Some(maker) = context.outer_expn(self.db) else { return Span { start: range.range.start().into() } };
        let (db, maker) = (self.db, MacroCallId::from(maker));
        *self.macros.entry(maker).or_insert_with(|| Span { start: written_at(db, maker).range.start().into() })
    }

    /// The place that a macro's `line!()`, `column!()` and `file!()` name.
    pub fn place_of_macro(&self, call: MacroCallId) -> Location {
        let place: FileRange = written_at(self.db, call);
        location_in(self.db, place.file_id.file_id(self.db), place.range.start().into())
    }

    /// Says which macro wrote the call of a macro.
    pub fn context_of_macro(&self, call: MacroCallId) -> Option<SyntaxContext> {
        let (file, start) = start_of(self.db, call);
        let file: MacroCallId = file.macro_file()?;
        Some(file.expansion_span_map(self.db).span_at(start).ctx)
    }
}

/// Where a person wrote the macro that this one comes from: the call itself, or
/// the outermost one around it. As rustc has it for `line!()` and for the place
/// of a panic.
fn written_at(db: &dyn HirDatabase, mut call: MacroCallId) -> FileRange {
    loop {
        let (file, start) = start_of(db, call);
        let within: MacroCallId = match file {
            HirFileId::FileId(file_id) => return FileRange { file_id, range: TextRange::empty(start) },
            HirFileId::MacroFile(within) => within,
        };
        let (place, context) = hir_expand::span_for_offset(db, within.expansion_span_map(db), start);
        match context.outer_expn(db) {
            Some(maker) => call = maker.into(),
            None => return place,
        }
    }
}

fn start_of(db: &dyn HirDatabase, call: MacroCallId) -> (HirFileId, TextSize) {
    match &call.loc(db).kind {
        MacroCallKind::FnLike { ast_id, .. } => (ast_id.file_id, ast_id.to_ptr(db).text_range().start()),
        kind @ (MacroCallKind::Derive { .. } | MacroCallKind::Attr { .. }) => {
            let place: FileRange = kind.original_call_range_with_input(db);
            (place.file_id.into(), place.range.start())
        }
    }
}
