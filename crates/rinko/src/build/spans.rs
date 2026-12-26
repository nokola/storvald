//! Where in the file an expression is, and which edition's rules it follows.

use base_db::FileId;
use hir_def::ExpressionStoreOwnerId;
use hir_def::expr_store::ExpressionStoreSourceMap;
use hir_def::hir::{ExprId, PatId};
use hir_expand::{FileRange, HirFileId, MacroCallId};
use hir_ty::db::HirDatabase;
use rustc_hash::FxHashMap;
use span::{Edition, SyntaxContext, TextRange, TextSize};
use syntax::ast::{self, AstNode};
use syntax::{AstPtr, SyntaxKind};

use crate::steps::Span;
use crate::world::{Location, location_in, start_of, start_of_macro, written_at};

/// Finds places in the source. Remembers the one it was asked last: most steps
/// of an expression come from one place.
pub struct Spans<'db> {
    db: &'db dyn HirDatabase,
    source_map: &'db ExpressionStoreSourceMap,
    /// The edition of the function's own crate.
    pub edition: Edition,
    /// Where the function starts, or the other item the code is in.
    file: FileId,
    start: u32,
    last: Option<(ExprId, Span)>,
    macros: FxHashMap<MacroCallId, Span>,
}

impl<'db> Spans<'db> {
    pub fn new(db: &'db dyn HirDatabase, source_map: &'db ExpressionStoreSourceMap, owner: ExpressionStoreOwnerId, edition: Edition) -> Spans<'db> {
        let (file, start): (FileId, u32) = start_of(db, owner);
        Spans { db, source_map, edition, file, start, last: None, macros: FxHashMap::default() }
    }

    pub fn line_of(&self, span: Span) -> u32 {
        location_in(self.db, self.file, self.start.wrapping_add(span.start)).line
    }

    pub fn at(&self, place: TextSize) -> Span {
        Span::at(u32::from(place).wrapping_sub(self.start))
    }

    /// Whether the source has this expression. One that rust-analyzer added,
    /// such as the `match` of a `?`, can lack a place of its own.
    pub fn has_place(&self, expr: ExprId) -> bool {
        self.source_map.expr_syntax(expr).is_ok()
    }

    /// Whether the macro of a call in the source is there.
    pub fn has_macro_call(&self, file: HirFileId, call: &ast::MacroCall) -> bool {
        self.source_map.macro_calls().any(|(known, _)| known.file_id == file && known.value == AstPtr::new(call))
    }

    /// The macros in the code, and those that they call.
    pub fn macro_calls(&self) -> impl Iterator<Item = MacroCallId> {
        self.source_map.macro_calls().map(|(_, call)| call)
    }

    pub fn of_macro(&self, call: MacroCallId) -> Span {
        self.at(written_at(self.db, call).range.start())
    }

    /// `None`: a macro wrote this part, and no person.
    pub fn written_by_person(&self, file: HirFileId, start: TextSize) -> Option<Span> {
        let HirFileId::MacroFile(call) = file else { return Some(self.at(start)) };
        let (range, context) = hir_expand::span_for_offset(self.db, call.expansion_span_map(self.db), start);
        context.outer_expn(self.db).is_none().then(|| self.at(range.range.start()))
    }

    /// Whether it is what a `format_args!` stands for: also the one in a `println!`.
    pub fn is_text(&self, expr: ExprId) -> bool {
        self.source_map.expr_syntax(expr).is_ok_and(|it| it.value.kind() == SyntaxKind::FORMAT_ARGS_EXPR)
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

    pub fn of_pat(&mut self, pat: PatId) -> Span {
        let Ok(source) = self.source_map.pat_syntax(pat) else { return Span::default() };
        self.in_file(source.file_id, source.value.syntax_node_ptr().text_range().start())
    }

    /// Where a method's name is, or the `[` of an index: what a panic in
    /// `a\n.b()\n.unwrap()` or in `list[9]` names.
    pub fn of_name(&mut self, call: ExprId) -> Span {
        let Ok(source) = self.source_map.expr_syntax(call) else { return self.of_expr(call) };
        let root = source.file_syntax(self.db);
        let node = source.value.syntax_node_ptr().to_node(&root);
        let range: Option<TextRange> = match ast::Expr::cast(node) {
            Some(ast::Expr::MethodCallExpr(call)) => call.name_ref().map(|name| name.syntax().text_range()),
            Some(ast::Expr::IndexExpr(index)) => index.l_brack_token().map(|bracket| bracket.text_range()),
            _ => None,
        };
        match range {
            Some(range) => self.in_file(source.file_id, range.start()),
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
        let HirFileId::MacroFile(call) = file else { return self.at(start) };
        let (range, context) = hir_expand::span_for_offset(self.db, call.expansion_span_map(self.db), start);
        // A person wrote this part, and the macro only passed it on.
        let Some(maker) = context.outer_expn(self.db) else { return self.at(range.range.start()) };
        let maker = MacroCallId::from(maker);
        if let Some(known) = self.macros.get(&maker) {
            return *known;
        }
        let span: Span = self.of_macro(maker);
        self.macros.insert(maker, span);
        span
    }

    /// The place that a macro's `line!()`, `column!()` and `file!()` name.
    pub fn place_of_macro(&self, call: MacroCallId) -> Location {
        let place: FileRange = written_at(self.db, call);
        location_in(self.db, place.file_id.file_id(self.db), place.range.start().into())
    }

    /// Says which macro wrote the call of a macro.
    pub fn context_of_macro(&self, call: MacroCallId) -> Option<SyntaxContext> {
        let (file, start) = start_of_macro(self.db, call);
        let file: MacroCallId = file.macro_file()?;
        Some(file.expansion_span_map(self.db).span_at(start).ctx)
    }
}
