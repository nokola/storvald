//! A system where the player can't look at other threads' stacks yet.

pub fn own_stack(_look: &mut dyn FnMut(&[usize])) -> bool {
    false
}

pub fn other_stacks(_look: &mut dyn FnMut(&[usize])) -> bool {
    false
}
