//! What makes the value of a constant or a static, and memory that lives as
//! long as the program.

use std::mem;

use hir_def::hir::{BindingId, ExprId};
use hir_ty::next_solver::Ty;
use rustc_ast_ir::Mutability;

use super::places::OpenPlace;
use super::{Adjusted, Builder, Done, Made};
use crate::steps::*;

impl<'db> Builder<'db> {
    /// The body of a constant or a static: only a value.
    ///
    /// What it borrows is never dropped. It may be a part of the value:
    /// `static NAMES: &[Name] = &[Name::new("a")];`.
    pub fn constant(&mut self, root: Adjusted) -> Done<()> {
        self.made.is_constant = true;
        self.new_local(self.type_of(root), None);
        self.push_scope();
        self.extend_value(root.id, None, None);
        self.write(&Place::of(RETURNED), root)?;
        self.pop_scope();
        self.end(End::Return);
        Ok(())
    }

    /// The steps that make a value on their own, apart from those made here.
    /// Gives their number in `Built::promoted`.
    pub fn add_promoted(&mut self, root: Adjusted) -> Done<u32> {
        let outer: Made<'db> = mem::replace(&mut self.made, Made::new());
        self.constant(root)?;
        let steps: Steps<'db> = self.finish()?;
        self.made = outer;
        self.made.closures.extend(&steps.closures);
        self.promoted.push(steps);
        Ok(self.promoted.len() as u32 - 1)
    }

    /// `const { inner }`: worked out once, and each use reads what came out.
    pub fn write_const_block(&mut self, to: &Place<'db>, inner: ExprId) -> Done<()> {
        let inner = Adjusted::fully(self, inner);
        let ty: Ty<'db> = self.type_of(inner);
        let index: u32 = self.add_promoted(inner)?;
        let from: OpenPlace<'db> = self.promoted_memory(index, ty, Mutability::Not);
        let from: Place<'db> = self.settle(&from).expect("starts at a local");
        self.set(to.clone(), Value::Use(Operand::Copy(from)));
        Ok(())
    }

    /// Memory for a value that is made here and lives as long as the program.
    ///
    /// Its steps in `Built::promoted` set nothing: they only ask for the
    /// memory.
    pub fn lasting_memory(&mut self, ty: Ty<'db>) -> OpenPlace<'db> {
        let block = Block { steps: Vec::new(), end: End::Return, end_span: Span::default(), end_at_panic: None };
        self.promoted.push(Steps {
            locals: vec![Local { ty, name: None }],
            param_count: 0,
            blocks: vec![block],
            flag_count: 0,
            closures: Vec::new(),
            cleanups: Vec::new(),
            scopes: Vec::new(),
        });
        self.promoted_memory(self.promoted.len() as u32 - 1, ty, Mutability::Mut)
    }

    pub fn promoted_memory(&mut self, index: u32, ty: Ty<'db>, mutability: Mutability) -> OpenPlace<'db> {
        let ty: Ty<'db> = self.types.reference(ty, mutability);
        let address = Operand::Constant(Constant::Promoted { index, ty });
        OpenPlace::of(self.set_temp(ty, Value::Use(address))).then(Part::Deref)
    }

    /// Declares a variable that lives as long as the program.
    pub fn lasting_variable(&mut self, variable: BindingId, value: ExprId) -> Done<()> {
        let memory: OpenPlace<'db> = self.lasting_memory(self.infer.binding_ty(variable));
        let to: Place<'db> = self.settle(&memory).expect("starts at a local");
        self.made.by_reference.push((variable, to.local));
        let value = Adjusted::fully(self, value);
        self.in_temporary_scope(|builder| builder.write(&to, value))
    }
}
