//! Numbers that look random, for which of several small things shows next.

/// A row of numbers that looks random (xorshift).
///
/// Needed in place of a crate of random numbers: which animation shows needs no
/// more.
pub(crate) struct Random {
    /// Never 0: the next number is 0 for ever after a 0.
    last: u32,
}

impl Random {
    /// The same numbers in the same order for the same `seed`.
    pub(crate) fn new(seed: u32) -> Random {
        Random { last: seed | 1 }
    }

    /// Seeded by the OS's random numbers: another row at each start of Storvald,
    /// and for each chat.
    pub(crate) fn seeded_by_os() -> Random {
        use std::hash::{BuildHasher, Hasher};
        // Each `RandomState` is seeded by the OS's random numbers.
        Random::new(std::collections::hash_map::RandomState::new().build_hasher().finish() as u32)
    }

    /// The next number, from 0 up to `count`, which it is not.
    pub(crate) fn below(&mut self, count: usize) -> usize {
        self.last ^= self.last << 13;
        self.last ^= self.last >> 17;
        self.last ^= self.last << 5;
        (self.last >> 8) as usize % count
    }
}
