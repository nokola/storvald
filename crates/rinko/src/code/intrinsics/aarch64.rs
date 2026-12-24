//! Instructions of 64-bit ARM that `core::arch` asks for by LLVM's names.
//!
//! Only those that the standard library, `hashbrown` and `memchr` get to: they
//! are where the others of ARM's vectors are plain `simd_…`.

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{InstBuilder, Value};

use crate::code::held::Held;
use crate::code::maker::{Done, Maker};
use crate::code::spot::Spot;

impl<'db> Maker<'_, 'db> {
    /// `None`: not known.
    pub(super) fn aarch64_instruction(&mut self, name: &str, args: &[Held<'db>], to: &Spot<'db>) -> Done<Option<()>> {
        match (name.split_once(".v").map_or(name, |(name, _)| name), args) {
            // `std::hint::spin_loop` has it for a short wait. The processor also
            // reads the instructions behind it anew.
            //
            // Cranelift has no such instruction. A fence is a short wait too,
            // and keeps reads and writes in order at least as well. Only a
            // program that changes its own code needs more, and that one needs
            // assembly or the system for the rest of it.
            ("isb", _) => {
                self.bcx.ins().fence();
            }
            ("neon.umaxp", [one, other]) => self.of_neighbours(one, other, to, IntCC::UnsignedGreaterThan)?,
            ("neon.uminp", [one, other]) => self.of_neighbours(one, other, to, IntCC::UnsignedLessThan)?,
            ("neon.smaxp", [one, other]) => self.of_neighbours(one, other, to, IntCC::SignedGreaterThan)?,
            ("neon.sminp", [one, other]) => self.of_neighbours(one, other, to, IntCC::SignedLessThan)?,
            _ => return Ok(None),
        }
        Ok(Some(()))
    }

    /// Of each two neighbours the one that `wins`: first those of `one`, then
    /// those of `other`.
    fn of_neighbours(&mut self, one: &Held<'db>, other: &Held<'db>, to: &Spot<'db>, wins: IntCC) -> Done<()> {
        let mut lanes: Vec<Value> = self.read_lanes(one)?;
        lanes.extend(self.read_lanes(other)?);
        let mut winners: Vec<Value> = Vec::with_capacity(lanes.len() / 2);
        for pair in lanes.chunks(2) {
            let does_first_win: Value = self.bcx.ins().icmp(wins, pair[0], pair[1]);
            winners.push(self.bcx.ins().select(does_first_win, pair[0], pair[1]));
        }
        self.write_lanes(to, &winners)
    }
}
