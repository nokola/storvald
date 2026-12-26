//! Values of a changed type that nobody can convert, because nothing tells
//! where they are.

use base_db::Crate;
use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use rinko_player::message::HeldValue;
use rustc_type_ir::ExistentialPredicate;
use rustc_type_ir::inherent::IntoKind;

use super::changed::Changed;
use super::{Edit, GiveUp};
use crate::code::Boxed;
use crate::world::any_in;

pub fn look<'db>(edit: &Edit<'_, 'db>, changed: &Changed<'_, 'db>) -> Result<(), GiveUp> {
    in_statics(edit, changed)?;
    in_boxes(edit, changed)
}

/// A static keeps its bytes when the new code goes in.
fn in_statics<'db>(edit: &Edit<'_, 'db>, changed: &Changed<'_, 'db>) -> Result<(), GiveUp> {
    let world = edit.world;
    for id in edit.statics {
        let ty: Ty<'db> = world.db.type_for_static(*id).instantiate_identity().skip_norm_wip();
        let Ok(ty) = world.fill(ty, GenericArgs::empty()) else { continue };
        // One that never changes gets its value anew.
        if changed.is_in(ty) && world.has_cell(ty).unwrap_or(true) {
            return Err(GiveUp::new(format!("the static `{}` holds a value that changed", world.static_name(*id))));
        }
    }
    Ok(())
}

/// Behind a `Box<dyn Trait>`, a value's type is known to nobody any more.
///
/// The takers know what they hold themselves: what is behind a trait of theirs,
/// and what their own source puts there. Of a closure or a future they know
/// nothing.
fn in_boxes<'db>(edit: &Edit<'_, 'db>, changed: &Changed<'_, 'db>) -> Result<(), GiveUp> {
    for boxed in edit.boxed {
        let Boxed { ty, of, by } = boxed;
        let is_taker = |krate: &Crate| edit.takers.iter().any(|taker| taker.krate == *krate);
        let is_behind_theirs: bool = of.as_ref().is_some_and(|(krate, name)| is_taker(krate) && !is_kept_by_project(edit, name));
        let has_code = || any_in(*ty, &mut |part| matches!(part.kind(), TyKind::Closure(..) | TyKind::Coroutine(..)));
        let is_taken: bool = is_behind_theirs || (by.as_ref().is_some_and(is_taker) && !has_code());
        if changed.is_held_in(*ty) && !is_taken {
            let of: &str = of.as_ref().map_or("Send", |(_, name)| name);
            let what: String = match ty.kind() {
                TyKind::Closure(..) => format!("a closure behind a `dyn {of}` holds a value that changed"),
                TyKind::Coroutine(..) => format!("a future behind a `dyn {of}` holds a value that changed"),
                _ => format!("a `{}` behind a `dyn {of}` holds a value that changed", changed.name(edit.world, *ty)),
            };
            return Err(GiveUp::new(what));
        }
    }
    Ok(())
}

/// Values that a function has while it runs. Only the player knows whether a
/// thread is in one.
///
/// Not found there: a value that only an address leads to which has no type,
/// such as `*mut ()`.
pub fn in_functions<'db>(edit: &Edit<'_, 'db>) -> Vec<HeldValue> {
    let changed: Changed<'_, 'db> = Changed::of(edit);
    let mut found: Vec<HeldValue> = Vec::new();
    for (function, holds) in edit.holds {
        if let Some(ty) = holds.iter().find_map(|ty| changed.part_in(*ty)) {
            let why: String = format!("a thread holds a value of `{}`, which changed", changed.name(edit.world, ty));
            found.push(HeldValue { function: *function, why: why.into() });
        }
    }
    found
}

/// Whether a type of the project has a `dyn` of this trait in it. Not one of a
/// taker, which can be live too.
fn is_kept_by_project(edit: &Edit<'_, '_>, of: &str) -> bool {
    let world = edit.world;
    let of_project = edit.before.values().filter(|one| edit.takers.iter().all(|taker| taker.krate != one.definition.krate));
    let mut fields = of_project.flat_map(|one| &one.definition.variants).flat_map(|variant| &variant.fields);
    let is_it = |ty: Ty<'_>| match ty.kind() {
        TyKind::Dynamic(bounds, _) => bounds.iter().any(|bound| matches!(bound.skip_binder(), ExistentialPredicate::Trait(it) if world.trait_name(it.def_id.0) == of)),
        _ => false,
    };
    fields.any(|field| any_in(field.ty, &mut |ty| is_it(ty)))
}
