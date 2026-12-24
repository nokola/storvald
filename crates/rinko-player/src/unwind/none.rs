//! A system the player does not know yet: it says so and runs no live code.

use crate::memory::Memory;
use crate::message::Unwind;

pub struct UnwindTable;

impl UnwindTable {
    pub fn new() -> Result<UnwindTable, String> {
        Err("live code can't run on this system".into())
    }

    pub fn add<'a>(&mut self, _: impl Iterator<Item = (usize, usize, &'a Unwind)>, _: &mut Memory) -> Result<(), String> {
        Ok(())
    }
}
