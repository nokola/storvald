//! The types of `std` that Rinko takes apart and puts together again around
//! a changed type.

use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use crate::world::World;

/// A type with others in it, and how source makes a new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container<'db> {
    Option(Ty<'db>),
    Result(Ty<'db>, Ty<'db>),
    Box(Ty<'db>),
    BoxedSlice(Ty<'db>),
    /// `new`: what makes an empty one, `add`: what puts an item in.
    List { item: Ty<'db>, new: &'static str, add: &'static str },
    Map { key: Ty<'db>, value: Ty<'db>, new: &'static str },
    /// One value inside, and what source takes it out with: `old.into_inner()`.
    Around { item: Ty<'db>, out: &'static str },
    /// `OnceCell`: one value or none.
    Once(Ty<'db>),
    /// An `Rc` or an `Arc`: others may point at the same value. `kind`: the
    /// type by its full path.
    Shared { item: Ty<'db>, kind: &'static str },
    /// Its `Weak`.
    Weak { item: Ty<'db>, kind: &'static str },
    /// `PhantomData`.
    Marker,
    Array { item: Ty<'db>, count: u64 },
}

const WITH_ROOM: &str = "with_capacity(old.len())";
const WITH_ROOM_AND_HASHER: &str = "with_capacity_and_hasher(old.len(), ::core::default::Default::default())";
const INNER: &str = "old.into_inner()";
/// A panic while the lock was held says nothing about the value's shape.
const LOCKED: &str = "(match old.into_inner() { Ok(inner) => inner, Err(broken) => broken.into_inner() })";

impl<'db> Container<'db> {
    /// `None`: no such type.
    pub fn of(world: &World<'db>, ty: Ty<'db>) -> Option<Container<'db>> {
        let (adt, args): (_, GenericArgs<'db>) = match ty.kind() {
            TyKind::Adt(adt, args) => (adt, args),
            TyKind::Array(item, count) => return Some(Container::Array { item, count: world.usize_of(count).ok()? }),
            _ => return None,
        };
        if world.is_live_adt(ty) {
            return None;
        }
        let mut types = args.as_slice().iter().filter_map(|arg| arg.ty());
        let (first, second): (Option<Ty<'db>>, Option<Ty<'db>>) = (types.next(), types.next());
        let item: Ty<'db> = first?;
        let list = |new: &'static str, add: &'static str| Container::List { item, new, add };
        Some(match world.adt_name(adt.def_id()).as_str() {
            "core::option::Option" => Container::Option(item),
            "core::result::Result" => Container::Result(item, second?),
            "alloc::boxed::Box" => match item.kind() {
                TyKind::Slice(item) => Container::BoxedSlice(item),
                TyKind::Str | TyKind::Dynamic(..) => return None,
                _ => Container::Box(item),
            },
            "alloc::vec::Vec" => list(WITH_ROOM, "push"),
            "alloc::collections::vec_deque::VecDeque" => list(WITH_ROOM, "push_back"),
            "alloc::collections::binary_heap::BinaryHeap" => list(WITH_ROOM, "push"),
            "alloc::collections::linked_list::LinkedList" => list("new()", "push_back"),
            "alloc::collections::btree::set::BTreeSet" => list("new()", "insert"),
            "std::collections::hash::set::HashSet" => list(WITH_ROOM_AND_HASHER, "insert"),
            "std::collections::hash::map::HashMap" => Container::Map { key: item, value: second?, new: WITH_ROOM_AND_HASHER },
            "alloc::collections::btree::map::BTreeMap" => Container::Map { key: item, value: second?, new: "new()" },
            "core::cell::Cell" | "core::cell::RefCell" | "core::cell::UnsafeCell" => Container::Around { item, out: INNER },
            "std::sync::poison::mutex::Mutex" | "std::sync::poison::rwlock::RwLock" => Container::Around { item, out: LOCKED },
            "core::cell::once::OnceCell" | "std::sync::once_lock::OnceLock" => Container::Once(item),
            // Rust 1.101 has them in `rcs`.
            "alloc::rc::Rc" | "alloc::rcs::rc::Rc" if is_plain(item) => Container::Shared { item, kind: "::std::rc::Rc" },
            "alloc::sync::Arc" | "alloc::rcs::arc::Arc" if is_plain(item) => Container::Shared { item, kind: "::std::sync::Arc" },
            "alloc::rc::Weak" | "alloc::rcs::rc::Weak" if is_plain(item) => Container::Weak { item, kind: "::std::rc::Rc" },
            "alloc::sync::Weak" | "alloc::rcs::arc::Weak" if is_plain(item) => Container::Weak { item, kind: "::std::sync::Arc" },
            "core::marker::PhantomData" => Container::Marker,
            _ => return None,
        })
    }

    /// How source puts a value into a new one, of those with one value inside.
    /// `None`: it is no such type.
    pub fn with_one(self) -> Option<(Ty<'db>, &'static str)> {
        match self {
            Container::Option(item) => Some((item, "Some")),
            Container::Box(item) | Container::Around { item, .. } | Container::Shared { item, .. } => Some((item, "new")),
            _ => None,
        }
    }
}

/// Whether a pointer to it is an address alone.
fn is_plain(ty: Ty<'_>) -> bool {
    !matches!(ty.kind(), TyKind::Slice(_) | TyKind::Str | TyKind::Dynamic(..))
}
