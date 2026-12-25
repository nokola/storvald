//! The end of a name that has to change with what is behind it.
//!
//! A change replaces a function by its name. A frame, a boxed closure and a
//! waiting future from before the change go on, and find the new code there.
//! That works while the new code keeps its values where the old one did, and
//! takes and returns the same. Where it does not, it gets another name, and
//! what is still going on keeps the old code to its end.

use std::cell::{Cell, RefCell};
use std::hash::{BuildHasher as _, Hash};

use hir_def::{CallableDefId, FunctionId, HasModule};
use hir_ty::next_solver::{GenericArgs, Ty};
use rinko_player::name::MARK;
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::GenericArgs as _;

use super::futures::kept_of;
use super::{ClosureId, CoroutineId, Instance, What, World};

#[derive(Default)]
pub(super) struct Marks<'db> {
    /// Of all that have been looked at.
    known: RefCell<FxHashMap<Instance<'db>, String>>,
    /// Those that are looked at now.
    inside: RefCell<Vec<What<'db>>>,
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
        self.mark(Instance::new(What::Poll(id), args), || {
            let mut held: Vec<String> = vec![self.type_name(args.as_coroutine().tupled_upvars_ty())];
            held.extend(self.kept_types(id, args).unwrap_or_default().into_iter().map(|ty| self.type_name(ty)));
            let places = kept_of(self.db, id).map(|kept| (kept.at_waits.clone(), kept.together.clone())).unwrap_or_default();
            mark_of((held, places))
        })
    }

    /// Of a closure: changes with what it captured, and with a closure or a
    /// future that it returns. One of the project's own: with all that it takes
    /// and returns.
    pub(super) fn mark_of_closure(&self, id: ClosureId<'db>, args: GenericArgs<'db>) -> String {
        self.mark(Instance::new(What::Closure(id), args), || {
            let closure = args.as_closure();
            let captured: Ty<'db> = closure.tupled_upvars_ty();
            let signature = closure.sig().skip_binder();
            if self.is_live(self.crate_of_body(id.loc(self.db).owner)) {
                return mark_of((self.type_name(captured), self.names_of(signature.inputs_and_output.as_slice(), args)));
            }
            let returned: Option<String> = self.hidden_type_in(signature.output(), args);
            match captured.is_unit() && returned.is_none() {
                true => String::new(),
                false => mark_of((self.type_name(captured), returned)),
            }
        })
    }

    /// `make`, once for each. A function can return itself, and a future can
    /// keep another one like itself: that one has no mark there.
    fn mark(&self, of: Instance<'db>, make: impl FnOnce() -> String) -> String {
        if let Some(known) = self.marks.known.borrow().get(&of) {
            return known.clone();
        }
        if self.marks.inside.borrow().contains(&of.what) {
            self.marks.is_cut.set(true);
            return String::new();
        }
        self.marks.inside.borrow_mut().push(of.what);
        let mark: String = make();
        self.marks.inside.borrow_mut().pop();
        let is_outermost: bool = !self.marks.is_inside();
        if is_outermost || !self.marks.is_cut.get() {
            self.marks.known.borrow_mut().insert(of, mark.clone());
        }
        if is_outermost {
            self.marks.is_cut.set(false);
        }
        mark
    }

    /// Of a function: changes with what it takes and returns, and with what is
    /// behind an `impl Trait` there.
    ///
    /// Needed because a loop that runs since before the change calls it with what
    /// it took then.
    pub(super) fn mark_of_function(&self, id: FunctionId, args: GenericArgs<'db>) -> String {
        if !self.is_live(id.krate(self.db)) {
            return String::new();
        }
        let declared = self.db.callable_item_signature(CallableDefId::FunctionId(id)).instantiate_identity().skip_norm_wip().skip_binder();
        self.mark(Instance::new(What::Function(id), args), || mark_of(self.names_of(declared.inputs_and_output.as_slice(), args)))
    }

    fn names_of(&self, types: &[Ty<'db>], args: GenericArgs<'db>) -> Vec<String> {
        types.iter().map(|ty| self.fill(*ty, args).map_or_else(|_| String::new(), |ty| self.type_name(ty))).collect()
    }

    /// The type's name, if there is a closure or a future in it.
    fn hidden_type_in(&self, ty: Ty<'db>, args: GenericArgs<'db>) -> Option<String> {
        let ty: Ty<'db> = self.fill(ty, args).ok()?;
        Some(self.type_name(ty)).filter(|name| name.contains("{closure#"))
    }
}

fn mark_of(held: impl Hash) -> String {
    format!("{MARK}{:08x}", rustc_hash::FxBuildHasher.hash_one(held) as u32)
}
