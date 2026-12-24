//! Where live code lies: in regions, so that old code makes room for new.
//!
//! New code goes into the open region, until that is full and another opens.
//! A region is freed as a whole: when no function's newest code is in it, and
//! no thread is in it or will return into it.

use std::ops::Range;

use crate::memory::{CODE_BYTES, Memory};
use crate::unwind::UnwindTable;
use crate::{calls, threads};

/// A region is one block, or several where one change is larger than that.
///
/// Small in this crate's tests, so that they fill many.
const BLOCK_BYTES: usize = if cfg!(test) { 1 << 16 } else { 1 << 20 };

/// Of a region with less newest code than one part in so many, the rest is
/// moved out. So old code takes at most this many times the room of the
/// newest.
const FULL_ENOUGH: usize = 4;

pub struct Regions {
    /// Where the first block starts.
    start: usize,
    /// Which blocks belong to a region.
    are_taken: Vec<bool>,
    all: Vec<Region>,
}

/// What a region is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Functions,
    /// The fixed addresses of functions, which stay for good.
    Slots,
}

struct Region {
    kind: Kind,
    start: usize,
    size: usize,
    /// New code goes in behind this many bytes.
    used: usize,
    /// How much of that is the newest code of its function, as
    /// `Regions::free_unused` counted it last.
    newest_bytes: usize,
    unwind: UnwindTable,
}

/// Where new code goes.
pub struct Room {
    /// Where its region starts.
    pub region: usize,
    pub at: usize,
}

impl Region {
    fn range(&self) -> Range<usize> {
        self.start..self.start + self.size
    }

    fn has_room(&self, size: usize) -> bool {
        self.used + size <= self.size
    }
}

impl Regions {
    pub fn new(memory: &Memory) -> Regions {
        Regions { start: memory.start(), are_taken: vec![false; CODE_BYTES / BLOCK_BYTES], all: Vec::new() }
    }

    /// Whether so much code fits into the open region.
    pub fn have_room(&self, kind: Kind, size: usize) -> bool {
        self.open(kind).is_some_and(|region| self.all[region].has_room(size))
    }

    /// The last one of its kind.
    fn open(&self, kind: Kind) -> Option<usize> {
        self.all.iter().rposition(|region| region.kind == kind)
    }

    /// Where the next code goes: at least `size` bytes of room.
    pub fn next(&mut self, kind: Kind, size: usize) -> Result<Room, String> {
        if !self.have_room(kind, size) {
            let blocks: usize = size.div_ceil(BLOCK_BYTES);
            let first: usize = self.are_taken.windows(blocks).position(|blocks| !blocks.contains(&true)).ok_or("the memory for live code is used up: start the program again")?;
            self.are_taken[first..first + blocks].fill(true);
            let (start, size) = (self.start + first * BLOCK_BYTES, blocks * BLOCK_BYTES);
            self.all.push(Region { kind, start, size, used: 0, newest_bytes: 0, unwind: UnwindTable::new(start, size) });
        }
        let region: &Region = self.open(kind).map(|region| &self.all[region]).ok_or("no region is open")?;
        Ok(Room { region: region.start, at: region.start + region.used })
    }

    /// Puts code where `next` said. `functions`: start, size and the place of
    /// the unwind data, sorted.
    pub fn put(&mut self, kind: Kind, code: &[u8], functions: &[(usize, usize, usize)], memory: &Memory) -> Result<(), String> {
        let Some(region) = self.open(kind) else { return Err("no region is open".into()) };
        let region: &mut Region = &mut self.all[region];
        region.used += memory.write_code(region.start + region.used, code)?;
        region.unwind.add(functions)
    }

    /// Frees every region that holds none of the `newest` code (address and
    /// size of each function) and no thread is in. Returns those that hold
    /// little of it: when that moves, they can be freed the next time.
    pub fn free_unused(&mut self, newest: impl Iterator<Item = (usize, usize)>, memory: &Memory) -> Vec<Range<usize>> {
        if !threads::CAN_LOOK {
            return Vec::new();
        }
        self.all.iter_mut().for_each(|region| region.newest_bytes = 0);
        for (address, size) in newest {
            if let Some(region) = self.all.iter_mut().find(|region| region.range().contains(&address)) {
                region.newest_bytes += size;
            }
        }
        let is_left = |region: &Region| region.kind == Kind::Functions && region.newest_bytes == 0;
        if self.all.iter().any(is_left) {
            let mut are_in_use: Vec<bool> = vec![false; self.are_taken.len()];
            let has_seen_all: bool = threads::mark_blocks_in_use(self.start, BLOCK_BYTES, &mut are_in_use);
            let blocks_of = |region: &Region| (region.start - self.start) / BLOCK_BYTES..(region.start + region.size - self.start) / BLOCK_BYTES;
            for region in self.all.extract_if(.., |region| has_seen_all && is_left(region) && !are_in_use[blocks_of(region)].contains(&true)) {
                self.are_taken[blocks_of(&region)].fill(false);
                calls::forget(region.range());
                memory.give_back(region.start, region.size);
            }
        }
        let is_nearly_empty = |region: &&Region| region.kind == Kind::Functions && region.newest_bytes > 0 && region.newest_bytes < region.used / FULL_ENOUGH;
        self.all.iter().filter(is_nearly_empty).map(Region::range).collect()
    }

    /// How much memory code takes, with what is left free at each region's
    /// end.
    #[cfg(all(test, target_arch = "x86_64"))]
    pub fn size_bytes(&self) -> usize {
        self.all.iter().map(|region| region.size).sum()
    }
}
