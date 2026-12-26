//! `include_bytes!`: rust-analyzer knows how long the file is, but not what is in it.

use hir_def::hir::ExprId;
use hir_expand::builtin::include_bytes_path;
use hir_ty::next_solver::Ty;
use rustc_type_ir::inherent::Ty as _;

use super::{Builder, Done};
use crate::refusal::no_file;
use crate::steps::*;

impl<'db> Builder<'db> {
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
