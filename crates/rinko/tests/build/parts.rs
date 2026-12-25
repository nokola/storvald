//! Where the parts of a type lie. On Linux and on a Mac, a C function takes a
//! value in registers by what each of its parts is.

use hir_ty::next_solver::GenericArgs;
use rinko::world::{BodyKey, Compiled, Instance, TypeLayout, What, World};
use rustc_layout::BackendRepr;

use super::source::{bodies, in_source};

struct NoSymbols;

impl Compiled for NoSymbols {
    fn symbol(&self, _: &str) -> Option<&str> {
        None
    }

    fn crate_number(&self, _: &str) -> Option<u64> {
        None
    }
}

/// How many bytes the numbers and addresses in a value have together.
fn bytes_of_parts<'db>(world: &World<'db>, of: &TypeLayout<'db>) -> u64 {
    match of.repr() {
        _ if of.has_no_bytes() => 0,
        BackendRepr::Scalar(_) => of.size_bytes(),
        _ => (0..of.layout.fields.count() as u32).map(|field| bytes_of_parts(world, &world.field(of, None, field).unwrap())).sum(),
    }
}

/// Red when a part is left out: the function then finds whatever its register
/// had, and calls it.
///
/// None of these types has a gap between its parts.
#[test]
fn the_parts_of_a_type_have_all_its_bytes() {
    let source: &str = "use std::{fmt::Debug, num::NonZeroU32, ptr::NonNull, rc::Rc, sync::Arc};
        pub fn takes(_: Box<dyn Debug>, _: Box<[u8]>, _: NonNull<str>, _: NonNull<u64>, _: Rc<[u8]>, _: Arc<dyn Debug>, _: &str, _: *const [u8], _: NonZeroU32, _: String, _: [NonNull<str>; 2], _: (Box<str>, usize)) {}";
    in_source(source, |db, krate| {
        let takes = bodies(db, krate).into_iter().find_map(|body| if let BodyKey::Function(id) = body.key { Some(id) } else { None }).unwrap();
        let world: World<'_> = World::new(db, krate.into(), [krate.into()], &NoSymbols);
        for ty in world.signature(&Instance::new(What::Function(takes), GenericArgs::empty())).unwrap().params {
            let of: TypeLayout<'_> = world.layout(ty).unwrap();
            assert_eq!(bytes_of_parts(&world, &of), of.size_bytes(), "`{}`", world.type_name(ty));
        }
    });
}
