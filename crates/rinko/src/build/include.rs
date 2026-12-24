//! `include_bytes!`: rust-analyzer knows neither the file nor its length.

use std::path::PathBuf;

use hir_def::hir::ExprId;
use hir_expand::tt;
use hir_ty::next_solver::{DbInterner, Ty, TyKind};
use hir_ty::{Adjust, PointerCast};
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::{IntoKind, Ty as _};
use rustc_type_ir::{TypeFoldable, TypeFolder, TypeSuperFoldable};
use syntax::ast::{self, AstNode, AstToken};

use super::{Adjusted, Builder, Done};
use crate::refusal::no_file;
use crate::steps::*;

impl<'db> Builder<'db> {
    /// The file's bytes. A local that takes them gets their real length in its
    /// type.
    pub fn write_included(&mut self, to: &Place<'db>, expr: ExprId) -> Done<()> {
        let bytes: Box<[u8]> = self.included_bytes(expr)?;
        self.included_lengths.push(bytes.len() as u64);
        if to.path.is_empty() {
            self.made.locals[to.local.0 as usize].ty = self.type_of_bytes(bytes.len());
        }
        self.set(to.clone(), Value::Use(Operand::Constant(Constant::Bytes(bytes))));
        Ok(())
    }

    /// The same where it becomes something else at once, as in
    /// `let bytes: &[u8] = include_bytes!("a.png")`.
    pub fn write_included_as(&mut self, to: &Place<'db>, expr: Adjusted) -> Done<()> {
        let is_slice: bool = self.adjustments(expr.id)[..expr.count]
            .iter()
            .any(|adjustment| matches!(adjustment.kind, Adjust::Pointer(PointerCast::Unsize)));
        // `&*x`, which Rust adds before, is `x` again.
        if !is_slice {
            return self.write_included(to, expr.id);
        }
        let from = Operand::Constant(Constant::Bytes(self.included_bytes(expr.id)?));
        self.set(to.clone(), Value::Cast { how: Cast::Unsize, from, to: self.type_of(expr) });
        Ok(())
    }

    fn type_of_bytes(&self, count: usize) -> Ty<'db> {
        let interner = self.types.interner();
        let bytes: Ty<'db> = Ty::new_array(interner, Ty::new_u8(interner), count as u64);
        self.types.reference(bytes, Mutability::Not)
    }

    fn included_bytes(&mut self, expr: ExprId) -> Done<Box<[u8]>> {
        let Some(path) = self.included_path(expr) else {
            return Err(self.refuse("`include_bytes!` of a path it can't work out"));
        };
        match std::fs::read(&path) {
            Ok(bytes) => Ok(bytes.into()),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Err(self.mistake(no_file(&path))),
            Err(why) => Err(self.refuse(format!("`include_bytes!` of {}: {why}", path.display()))),
        }
    }

    /// Beside the file with the macro. `concat!` and `env!` in the macro are
    /// worked out by rust-analyzer already.
    fn included_path(&self, expr: ExprId) -> Option<PathBuf> {
        let call = self.spans.macro_call(expr)?;
        let kind = &call.loc(self.db).kind;
        let (argument, ..) = call.macro_arg_considering_derives(self.db, kind);
        let written: String = argument.iter().find_map(|part| match part {
            tt::TtElement::Leaf(tt::Leaf::Literal(literal)) => Some(literal.to_string()),
            _ => None,
        })?;
        let beside = kind.file_id().original_file_respecting_includes(self.db).file_id(self.db);
        let root = self.db.file_source_root(beside).source_root_id(self.db);
        let source_root = self.db.source_root(root).source_root(self.db);
        let folder = source_root.path_for_file(&beside)?.as_path()?.parent()?;
        Some(folder.join(text_of_literal(&written)?).normalize().into())
    }
}

/// Puts the length of the included file into the types that rust-analyzer left
/// open, such as that of `*bytes` after `let bytes = include_bytes!("a.png");`.
///
/// `lengths`: of all files included here. With two that differ nothing says
/// which one a type is of, and the types stay as they are.
pub fn fill_lengths<'db>(interner: DbInterner<'db>, steps: &mut Steps<'db>, lengths: &[u64]) {
    let Some(&length) = lengths.first().filter(|first| lengths.iter().all(|length| length == *first)) else { return };
    let mut filler = LengthFiller { interner, length };
    for local in &mut steps.locals {
        local.ty = local.ty.fold_with(&mut filler);
    }
    for block in &mut steps.blocks {
        for step in &mut block.steps {
            if let StepKind::Set { value: Value::Cast { to, .. }, .. } = &mut step.kind {
                *to = to.fold_with(&mut filler);
            }
        }
        if let End::Call(Call { what: Callee::Function { args, .. }, .. }) = &mut block.end {
            *args = args.fold_with(&mut filler);
        }
    }
}

struct LengthFiller<'db> {
    interner: DbInterner<'db>,
    length: u64,
}

impl<'db> TypeFolder<DbInterner<'db>> for LengthFiller<'db> {
    fn cx(&self) -> DbInterner<'db> {
        self.interner
    }

    fn fold_ty(&mut self, ty: Ty<'db>) -> Ty<'db> {
        match ty.kind() {
            TyKind::Array(item, count) if count.is_error() => Ty::new_array(self.interner, item, self.length),
            _ => ty.super_fold_with(self),
        }
    }
}

/// The text a string literal stands for: `"a\\b"` and `r"a\b"` are the same.
fn text_of_literal(literal: &str) -> Option<String> {
    let source: String = format!("const TEXT: &str = {literal};");
    let file = ast::SourceFile::parse(&source, span::Edition::CURRENT).tree();
    let text = file.syntax().descendants_with_tokens().find_map(|part| ast::String::cast(part.into_token()?))?;
    Some(text.value().ok()?.into_owned())
}
