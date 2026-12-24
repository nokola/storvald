//! A system the player does not know yet: it says so and runs no live code.

use super::Around;
use crate::message::Unwind;

pub struct UnwindTable;

pub fn data_of(_unwind: &Unwind, _list: &[u8], _around: &Around) -> Result<Vec<u8>, String> {
    Err("live code can't run on this system".into())
}

pub extern "C" fn clean_up() {}

impl UnwindTable {
    pub fn new(_start: usize, _size: usize) -> UnwindTable {
        UnwindTable
    }

    pub fn add(&mut self, _functions: &[(usize, usize, usize)]) -> Result<(), String> {
        Ok(())
    }
}
