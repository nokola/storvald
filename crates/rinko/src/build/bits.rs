//! A set of numbers, each kept as one bit.

use smallvec::SmallVec;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bits(SmallVec<[u64; 2]>);

impl Bits {
    /// An empty set with room for the numbers below `count`.
    pub fn new(count: usize) -> Bits {
        Bits(SmallVec::from_elem(0, count.div_ceil(64)))
    }

    pub fn has(&self, number: u32) -> bool {
        self.0[number as usize / 64] >> (number % 64) & 1 == 1
    }

    pub fn set(&mut self, number: u32, is_in: bool) {
        let bit: u64 = 1 << (number % 64);
        let word: &mut u64 = &mut self.0[number as usize / 64];
        if is_in { *word |= bit } else { *word &= !bit }
    }

    /// Adds all that is in `other`. Gives whether anything of it was new.
    pub fn join(&mut self, other: &Bits) -> bool {
        let mut is_new: bool = false;
        for (mine, other) in self.0.iter_mut().zip(&other.0) {
            is_new |= *other & !*mine != 0;
            *mine |= *other;
        }
        is_new
    }
}
