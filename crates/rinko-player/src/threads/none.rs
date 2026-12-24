//! A system where the player can't look at other threads' stacks yet.
//!
//! Linux and macOS have ways (a signal; `thread_suspend`), which nobody has
//! tried here.

pub fn each_stack(_look: &mut dyn FnMut(&[usize])) -> bool {
    false
}
