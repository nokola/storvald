//! A `const fn` has the array it makes on its stack: 16 MB here.

use std::sync::atomic::{AtomicU64, Ordering};

const COUNT: usize = 1 << 20;

struct Ledger {
    entries: [(AtomicU64, AtomicU64); COUNT],
}

impl Ledger {
    const fn new() -> Ledger {
        let entries = [const { (AtomicU64::new(0), AtomicU64::new(7)) }; COUNT];
        Ledger { entries }
    }
}

static LEDGER: Ledger = Ledger::new();

fn main() {
    let sum = || LEDGER.entries.iter().map(|(_, amount)| amount.load(Ordering::Relaxed)).sum::<u64>();
    println!("{}", sum());
    LEDGER.entries[COUNT - 1].1.store(9, Ordering::Relaxed);
    println!("{}", sum());
}
