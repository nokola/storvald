//! `Rc` and `Arc`: values that several others point at.
//!
//! The first one that is converted makes the new value, and every other one
//! finds it by the old one's address. The old value is moved out of its place
//! once, so nothing may drop it there: each old pointer is forgotten and not
//! dropped. The new place is known before it is filled, because a value can
//! lead back to itself.

/// What each crate that converts one has in its `OLD_MODULE`.
pub const HELPERS: &str = "\
/// An old value that others share, and the new one in its place.
struct Shared {
    old: *const (),
    new: *const (),
    /// How many old pointers have become new ones, and how many weak ones.
    met: (usize, usize),
    /// How many there are.
    count: fn(*const ()) -> (usize, usize),
}

static mut SHARED: ::std::vec::Vec<Shared> = ::std::vec::Vec::new();

fn shared() -> &'static mut ::std::vec::Vec<Shared> {
    unsafe { &mut *(&raw mut SHARED) }
}

fn shared_at(old: *const ()) -> ::core::option::Option<&'static mut Shared> {
    for one in shared().iter_mut() {
        if one.old == old {
            return Some(one);
        }
    }
    None
}

pub fn rinko_finish() {
    for one in ::core::mem::take(shared()) {
        if (one.count)(one.old) != one.met {
            panic!(\"something else in the program shares a value that changed\");
        }
    }
}
";

/// The body of a function that makes a `Rc<New>` of `old: Rc<Old>`, or a
/// `Weak` of a `Weak`. `kind`: `::std::rc::Rc` or `::std::sync::Arc`. `item`:
/// the expression that makes a `New` of `old: Old`.
pub fn body(kind: &str, old: &str, new: &str, item: &str, is_weak: bool) -> String {
    let start: &str = match is_weak {
        true => "\
if old.strong_count() == 0 {
    return ::core::default::Default::default();
}
let at: *const Old = old.as_ptr();
::core::mem::forget(old);",
        false => "let at: *const Old = Kind::into_raw(old);",
    };
    let end: &str = match is_weak {
        true => "\
one.met.1 += 1;
let strong = ::core::mem::ManuallyDrop::new(unsafe { Kind::from_raw(new) });
Kind::downgrade(&strong)",
        false => "\
one.met.0 += 1;
// The one that was made has a count for the first pointer.
if one.met.0 > 1 {
    unsafe { Kind::increment_strong_count(new) };
}
unsafe { Kind::from_raw(new) }",
    };
    format!(
        "\
type Old = {old};
type New = {new};
use {kind} as Kind;
fn convert(old: Old) -> New {{
    {item}
}}
fn count(old: *const ()) -> (usize, usize) {{
    let old = ::core::mem::ManuallyDrop::new(unsafe {{ Kind::from_raw(old.cast::<Old>()) }});
    (Kind::strong_count(&old), Kind::weak_count(&old))
}}
{start}
if shared_at(at.cast()).is_none() {{
    let new: *const New = Kind::into_raw(Kind::<New>::new_uninit()).cast();
    shared().push(Shared {{ old: at.cast(), new: new.cast(), met: (0, 0), count }});
    unsafe {{ new.cast_mut().write(convert(at.read())) }};
}}
let one: &mut Shared = shared_at(at.cast()).unwrap();
let new: *const New = one.new.cast();
{end}"
    )
}
