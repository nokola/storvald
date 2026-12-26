//! `include_bytes!`: rust-analyzer knows how long the file is, but not what is in it.
//! `include_str!`: it knows the text of most files (`text_not_given`).

use std::io;
use std::path::PathBuf;

use hir_def::hir::ExprId;
use hir_expand::builtin::{EagerExpander, include_bytes_path};
use hir_expand::{MacroCallId, MacroDefKind};
use hir_ty::next_solver::Ty;
use rustc_type_ir::inherent::Ty as _;
use vfs::VfsPath;

use super::{Builder, Done};
use crate::refusal::no_file;
use crate::steps::*;

impl<'db> Builder<'db> {
    /// The files that `include_str!` and `include_bytes!` name here. Refuses an
    /// `include_str!` of one that can't be read.
    pub fn included_files(&mut self) -> Done<Box<[PathBuf]>> {
        let mut files: Vec<PathBuf> = Vec::new();
        for call in self.spans.macro_calls().collect::<Vec<MacroCallId>>() {
            let MacroDefKind::BuiltInEager(_, which @ (EagerExpander::IncludeStr | EagerExpander::IncludeBytes)) = call.loc(self.db).def.kind else { continue };
            let Some(path) = include_bytes_path(self.db, call) else { continue };
            if let EagerExpander::IncludeStr = which
                && let Some(Err(why)) = self.text_not_given(call)
            {
                let what: String = if why.kind() == io::ErrorKind::NotFound { no_file(&path) } else { format!("can't read {}: {why}", path.display()) };
                let span: Span = self.spans.of_macro(call);
                return Err(self.mistake_at(what, span));
            }
            files.push(path);
        }
        Ok(files.into())
    }

    /// The text of an `include_str!` whose file rust-analyzer was not given. `None`: it
    /// was, and has the text.
    ///
    /// Needed because it takes such a text for empty, and says nothing.
    /// `project::files` gives it each file that the source names, but not one whose
    /// name a macro puts together: `include_str!(concat!("pages/", $name))`.
    pub(super) fn text_not_given(&self, call: MacroCallId) -> Option<io::Result<String>> {
        let path: PathBuf = include_bytes_path(self.db, call)?;
        let by = call.loc(self.db).kind.file_id().original_file_respecting_includes(self.db).file_id(self.db);
        let root = self.db.source_root(self.db.file_source_root(by).source_root_id(self.db)).source_root(self.db);
        let is_given: bool = root.file_for_path(&VfsPath::new_real_path(path.to_str()?.to_string())).is_some();
        (!is_given).then(|| std::fs::read_to_string(path))
    }

    /// The file's bytes.
    pub fn write_included(&mut self, to: &Place<'db>, expr: ExprId) -> Done<()> {
        let bytes: Box<[u8]> = self.included_bytes(expr)?;
        let interner = self.types.interner();
        let as_read: Ty<'db> = Ty::new_array(interner, Ty::new_u8(interner), bytes.len() as u64);
        // The file was saved after rust-analyzer asked for its length. The next update
        // has it right.
        if self.infer.expr_ty(expr).builtin_deref(true) != Some(as_read) {
            return Err(self.refuse("`include_bytes!` of a file that is being written"));
        }
        self.set(to.clone(), Value::Use(Operand::Constant(Constant::Bytes(bytes))));
        Ok(())
    }

    fn included_bytes(&mut self, expr: ExprId) -> Done<Box<[u8]>> {
        let Some(path) = self.spans.macro_call(expr).and_then(|call| include_bytes_path(self.db, call)) else {
            return Err(self.refuse("`include_bytes!` of a path it can't work out"));
        };
        match std::fs::read(&path) {
            Ok(bytes) => Ok(bytes.into()),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Err(self.mistake(no_file(&path))),
            Err(why) => Err(self.refuse(format!("`include_bytes!` of {}: {why}", path.display()))),
        }
    }
}
