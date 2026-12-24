//! The end of a name that has to change with what is behind it.
//!
//! A change replaces a function by its name. A frame, a boxed closure and a
//! waiting future from before the change go on, and find the new code there.
//! That works while the new code keeps its values where the old one did. Where
//! it does not, it gets another name, and what is still going on keeps the old
//! code to its end.

use std::cell::{Cell, RefCell};
use std::hash::{BuildHasher as _, Hash};

use hir_def::{CallableDefId, FunctionId, HasModule};
use hir_ty::next_solver::{GenericArgs, Ty};
use rustc_hash::FxHashMap;
use rustc_type_ir::TypeVisitableExt as _;
use rustc_type_ir::inherent::GenericArgs as _;

use super::futures::kept_of;
use super::{CoroutineId, World};

#[derive(Default)]
pub(super) struct Marks<'db> {
    futures: RefCell<FxHashMap<(CoroutineId<'db>, GenericArgs<'db>), String>>,
    /// The `async` blocks that are looked at now.
    inside: RefCell<Vec<CoroutineId<'db>>>,
    /// Whether one of them was found again inside of itself.
    is_cut: Cell<bool>,
}

impl Marks<'_> {
    /// Whether a name that is made now is only a part of another one's mark.
    /// It may not be whole then.
    pub fn is_inside(&self) -> bool {
        !self.inside.borrow().is_empty()
    }
}

impl<'db> World<'db> {
    /// Of an `async` block: changes with what its future captured and keeps.
    pub(super) fn mark_of_future(&self, id: CoroutineId<'db>, args: GenericArgs<'db>) -> String {
        if let Some(known) = self.marks.futures.borrow().get(&(id, args)) {
            return known.clone();
        }
        if self.marks.inside.borrow().contains(&id) {
            // A future can keep a `Box` of another one like it.
            self.marks.is_cut.set(true);
            return String::new();
        }
        self.marks.inside.borrow_mut().push(id);
        let mut held: Vec<String> = vec![self.type_name(args.as_coroutine().tupled_upvars_ty())];
        held.extend(self.kept_types(id, args).unwrap_or_default().into_iter().map(|ty| self.type_name(ty)));
        self.marks.inside.borrow_mut().pop();
        let places = kept_of(self.db, id).map(|kept| (kept.at_waits.clone(), kept.together.clone())).unwrap_or_default();
        let mark: String = mark_of((held, places));
        let is_outermost: bool = !self.marks.is_inside();
        if is_outermost || !self.marks.is_cut.get() {
            self.marks.futures.borrow_mut().insert((id, args), mark.clone());
        }
        if is_outermost {
            self.marks.is_cut.set(false);
        }
        mark
    }

    /// Of a closure: changes with what it captured, and with a closure or a
    /// future that it returns.
    pub(super) fn mark_of_closure(&self, args: GenericArgs<'db>) -> String {
        let closure = args.as_closure();
        let captured: Ty<'db> = closure.tupled_upvars_ty();
        let returned: Option<String> = self.hidden_type_in(closure.sig().skip_binder().output(), args);
        match captured.is_unit() && returned.is_none() {
            true => String::new(),
            false => mark_of((self.type_name(captured), returned)),
        }
    }

    /// Of a function that returns an `impl Trait`: changes with the closure or
    /// the future behind that.
    pub(super) fn mark_of_function(&self, id: FunctionId, args: GenericArgs<'db>) -> String {
        if !self.is_live(id.krate(self.db)) {
            return String::new();
        }
        let declared = self.db.callable_item_signature(CallableDefId::FunctionId(id)).instantiate_identity().skip_norm_wip().skip_binder();
        let returned: Option<String> = match declared.output().has_opaque_types() {
            true => self.hidden_type_in(declared.output(), args),
            false => None,
        };
        returned.map(mark_of).unwrap_or_default()
    }

    /// The type's name, if there is a closure or a future in it.
    fn hidden_type_in(&self, ty: Ty<'db>, args: GenericArgs<'db>) -> Option<String> {
        let ty: Ty<'db> = self.fill(ty, args).ok()?;
        Some(self.type_name(ty)).filter(|name| name.contains("{closure#"))
    }
}

fn mark_of(held: impl Hash) -> String {
    format!(" with {:08x}", rustc_hash::FxBuildHasher.hash_one(held) as u32)
}
