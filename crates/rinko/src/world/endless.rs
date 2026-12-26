//! Types that get larger with every call.

use std::ops::ControlFlow;

use hir_ty::next_solver::{DbInterner, Ty};
use rustc_type_ir::{TypeSuperVisitable, TypeVisitable, TypeVisitor};

use super::{Instance, What, World};
use crate::refusal::Refusal;
use crate::steps::Span;

/// The largest type of rustc's own tests names 540,000 others. rustc took no more than
/// this for years.
const MOST_PARTS: usize = 1 << 20;
/// How many types can be inside each other. rustc ends at 128, if the program does not
/// ask for more.
const DEEPEST: usize = 512;

impl<'db> World<'db> {
    /// Refuses a function whose types are larger than any program needs.
    ///
    /// Needed because `fn grow<T>(t: T) { grow(Some(t)) }` calls another function each
    /// time, and Rinko would make them until the memory is full.
    pub fn refuse_endless_type(&self, of: &Instance<'db>) -> Result<(), Refusal> {
        let own: Option<Ty<'db>> = match of.what {
            What::CallThroughPointer(ty) | What::Drop(ty) | What::DropParts(ty) | What::PutInPlace(ty) | What::Clone(ty) => Some(ty),
            _ => None,
        };
        let is_endless = |ty: &Ty<'db>| ty.visit_with(&mut Size { parts_left: MOST_PARTS, depth_left: DEEPEST }).is_break();
        match own.into_iter().chain(of.args.types()).find(is_endless) {
            Some(ty) => Err(Refusal::mistake(format!("a type that gets larger without end: `{}`", self.short_name(ty)), Span::default())),
            None => Ok(()),
        }
    }
}

/// Stops where nothing is left.
struct Size {
    parts_left: usize,
    depth_left: usize,
}

impl<'db> TypeVisitor<DbInterner<'db>> for Size {
    type Result = ControlFlow<()>;

    fn visit_ty(&mut self, ty: Ty<'db>) -> ControlFlow<()> {
        if self.parts_left == 0 || self.depth_left == 0 {
            return ControlFlow::Break(());
        }
        self.parts_left -= 1;
        self.depth_left -= 1;
        ty.super_visit_with(self)?;
        self.depth_left += 1;
        ControlFlow::Continue(())
    }
}
