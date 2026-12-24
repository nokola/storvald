//! The check that a type which holds the program's state is the same bytes
//! whatever that state is.
//!
//! Needed because the cargo feature `live` takes a `Program<AppState>` for a
//! `Program<LiveApp>` (`live::page_calls`): a field that holds a state by value
//! would have compiled TurboDot read a page's memory as something else.

use crate::app::App;

/// A state as unlike `()` as it gets: large, and placed at every 64th byte.
#[repr(align(64))]
pub(crate) struct LargeState(#[allow(dead_code)] [u8; 4096]);

impl App for LargeState {}

/// Fails unless `$type`, which names its state `A`, has the same size and
/// alignment and the same place for each field with two unlike states. Every
/// field must be listed: one that is missing does not compile.
macro_rules! assert_same_layout {
    ($name:ident<A>, $type:ty, { $($(#[$attr:meta])* $field:ident),* $(,)? }) => {{
        fn places<A: crate::App>() -> Vec<(&'static str, usize)> {
            let _every_field_is_listed = |value: &$type| {
                let $name { $($(#[$attr])* $field: _),* } = value;
            };
            let mut places: Vec<(&'static str, usize)> = vec![("size", size_of::<$type>()), ("alignment", align_of::<$type>())];
            $($(#[$attr])* { places.push((stringify!($field), std::mem::offset_of!($type, $field))); })*
            places
        }
        assert_eq!(places::<()>(), places::<crate::same_layout::LargeState>(), "{}", stringify!($type));
    }};
}
pub(crate) use assert_same_layout;

/// As `assert_same_layout`, for a type with no fields to name: its size and
/// alignment alone.
macro_rules! assert_same_size {
    ($type:ident<A>) => {{
        fn of<A: 'static>() -> (usize, usize) {
            (size_of::<$type<A>>(), align_of::<$type<A>>())
        }
        assert_eq!(of::<()>(), of::<crate::same_layout::LargeState>(), "{}", stringify!($type));
    }};
}
pub(crate) use assert_same_size;
