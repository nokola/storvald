//! Finds what rustc compiled into this program, by its symbol.
//!
//! Rinko links a table into the player it builds: the address of every
//! function and static that live code may name. A program without the table
//! runs live code too, as long as that calls nothing compiled.

use std::slice;
use std::sync::OnceLock;

/// The table's symbol.
pub const TABLE_NAME: &str = "rinko_symbols";

/// How the table starts. Its entries follow: first the functions, then the
/// statics, each sorted by `name_hash`.
#[repr(C)]
pub struct TableStart {
    pub function_count: u64,
    pub static_count: u64,
}

#[repr(C)]
pub struct Entry {
    /// `hash_of` the symbol. Without the names themselves, which are ten times
    /// as long as all the rest.
    pub name_hash: u64,
    pub address: usize,
}

/// Something with an address outside of live code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    pub address: usize,
    /// Not a static: a call may reach it by a jump in between.
    pub is_function: bool,
}

struct Table {
    functions: &'static [Entry],
    statics: &'static [Entry],
}

static TABLE: OnceLock<Table> = OnceLock::new();

/// Tells the player where the table is.
///
/// # Safety
///
/// The table is what Rinko's `player_build` wrote, for this version, and stays
/// where it is.
pub unsafe fn use_table(start: *const TableStart) {
    // SAFETY: the caller's word.
    TABLE.get_or_init(|| unsafe {
        let entries: *const Entry = start.add(1).cast();
        let function_count: usize = (*start).function_count as usize;
        Table { functions: slice::from_raw_parts(entries, function_count), statics: slice::from_raw_parts(entries.add(function_count), (*start).static_count as usize) }
    });
}

pub fn find(symbol: &str) -> Option<Found> {
    let table: &Table = TABLE.get()?;
    let name_hash: u64 = hash_of(symbol);
    let address_in = |entries: &[Entry]| entries.binary_search_by_key(&name_hash, |entry| entry.name_hash).ok().map(|at| entries[at].address);
    match address_in(table.functions) {
        Some(address) => Some(Found { address, is_function: true }),
        None => address_in(table.statics).map(|address| Found { address, is_function: false }),
    }
}

/// The same in Rinko, which writes the table, and in the player, which reads
/// it (FNV-1a). Rinko makes sure that no two symbols share one.
pub const fn hash_of(symbol: &str) -> u64 {
    let bytes: &[u8] = symbol.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut at: usize = 0;
    while at < bytes.len() {
        hash = (hash ^ bytes[at] as u64).wrapping_mul(0x100_0000_01b3);
        at += 1;
    }
    hash
}
