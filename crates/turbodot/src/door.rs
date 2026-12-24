//! `door!`: a function of `Program` that does its work in compiled TurboDot,
//! also when the project's own code is live.
//!
//! Needed because `Program<AppState>` is generic: the program that knows
//! `AppState` makes all of its functions itself. With live code (`crate::live`)
//! that is Rinko, and a project's test that calls `Program::frame` had it make
//! TurboDot's whole frame from source. Behind a door it makes two lines.
//!
//! ```ignore
//! pub fn frame(&mut self, view: SizeEpx, dt: f32) -> bool {
//!     door!(self.frame_body(view: SizeEpx, dt: f32) -> bool)
//! }
//!
//! fn frame_body(&mut self, view: SizeEpx, dt: f32) -> bool {
//! ```

/// Calls `Program::<body>` with these arguments: the only thing in the function
/// it stands in, whose state type is `A`. With `&` before `self` for a function
/// that changes nothing.
#[cfg(not(feature = "live"))]
macro_rules! door {
    ($(&)? $self:ident.$body:ident($($arg:ident: $type:ty),*) $(-> $result:ty)?) => {
        $self.$body($($arg),*)
    };
}

#[cfg(feature = "live")]
macro_rules! door {
    (&$self:ident.$body:ident($($arg:ident: $type:ty),*) $(-> $result:ty)?) => {{
        // Without a type to fill in, so rustc makes it once, in TurboDot.
        fn compiled(program: &crate::Program<crate::live::LiveApp>, $($arg: $type),*) $(-> $result)? {
            program.$body($($arg),*)
        }
        let _call: crate::live::CallIn = crate::live::CallIn::from::<A>();
        compiled(crate::live::live_program_ref($self), $($arg),*)
    }};
    ($self:ident.$body:ident($($arg:ident: $type:ty),*) $(-> $result:ty)?) => {{
        fn compiled(program: &mut crate::Program<crate::live::LiveApp>, $($arg: $type),*) $(-> $result)? {
            program.$body($($arg),*)
        }
        let _call: crate::live::CallIn = crate::live::CallIn::from::<A>();
        compiled(crate::live::live_program_mut($self), $($arg),*)
    }};
}

pub(crate) use door;

/// A part of `Program`. With live code compiled TurboDot drops it
/// (`Program::drop_own_parts`): what drops a value is generic too, and all that
/// a page is made of is thousands of lines for that.
///
/// WARNING: `program.part = own(new)` never drops the old part then. Write a new
/// one through a reference to it: `let part: &mut Part = &mut program.part;`.
#[cfg(not(feature = "live"))]
pub(crate) type Own<T> = T;
#[cfg(feature = "live")]
pub(crate) type Own<T> = std::mem::ManuallyDrop<T>;

#[cfg(not(feature = "live"))]
pub(crate) fn own<T>(part: T) -> Own<T> {
    part
}

#[cfg(feature = "live")]
pub(crate) fn own<T>(part: T) -> Own<T> {
    std::mem::ManuallyDrop::new(part)
}
