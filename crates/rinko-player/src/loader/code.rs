//! The machine code of one change, put together before it goes to its place.

use std::collections::HashMap;
use std::sync::Arc;

use crate::compiled::Found;
use crate::links::{self, FAR_JUMP_BYTES};
use crate::message::{Function, LinkKind, Target};

/// Processors like a function to start here.
const FUNCTION_ALIGN: usize = 16;

/// Functions one behind the other, then the jumps they need to reach what is
/// far away.
pub struct Code {
    start: usize,
    pub bytes: Vec<u8>,
    pub functions: Vec<PlacedFunction>,
    /// By where it goes: where the jump is.
    far_jumps: HashMap<usize, usize>,
}

pub struct PlacedFunction {
    pub function: Arc<Function>,
    pub address: usize,
    /// A copy that runs before the change is in place (`Places::early`).
    pub is_early: bool,
}

impl Code {
    /// `start`: where the bytes will go.
    pub fn new(start: usize) -> Code {
        Code { start, bytes: Vec::new(), functions: Vec::new(), far_jumps: HashMap::new() }
    }

    /// Adds a function, without its links. Returns its address.
    pub fn add(&mut self, function: Arc<Function>, is_early: bool) -> usize {
        self.bytes.resize(self.bytes.len().next_multiple_of(FUNCTION_ALIGN), 0);
        let address: usize = self.start + self.bytes.len();
        self.bytes.extend_from_slice(&function.code);
        self.functions.push(PlacedFunction { function, address, is_early });
        address
    }

    /// Writes every function's links. `find`: the address of a target, for an
    /// early copy or not.
    pub fn link(&mut self, find: impl Fn(&Target, bool) -> Result<Found, String>) -> Result<(), String> {
        for index in 0..self.functions.len() {
            let PlacedFunction { function, address, is_early } = &self.functions[index];
            let (function, address, is_early) = (function.clone(), *address, *is_early);
            for link in &function.links {
                if link.at as usize + links::link_bytes(link.kind) > function.code.len() {
                    return Err(format!("a link of `{}` is outside of its code", function.name));
                }
                let found: Found = find(&link.to, is_early)?;
                self.write_link(address - self.start + link.at as usize, link.kind, found, link.add).map_err(|_| format!("{:?} is too far away for `{}`", link.to, function.name))?;
            }
        }
        Ok(())
    }

    fn write_link(&mut self, at: usize, kind: LinkKind, to: Found, add: i64) -> Result<(), links::TooFar> {
        let add: usize = add as usize;
        let written = links::write_link(&mut self.bytes, at, self.start, kind, to.address.wrapping_add(add));
        if written.is_ok() || !to.is_function || !matches!(kind, LinkKind::Relative32 | LinkKind::ArmCall26) {
            return written;
        }
        let jump: usize = self.far_jump_to(to.address);
        links::write_link(&mut self.bytes, at, self.start, kind, jump.wrapping_add(add))
    }

    fn far_jump_to(&mut self, address: usize) -> usize {
        *self.far_jumps.entry(address).or_insert_with(|| {
            self.bytes.resize(self.bytes.len().next_multiple_of(FAR_JUMP_BYTES), 0);
            let jump: usize = self.start + self.bytes.len();
            self.bytes.extend_from_slice(&links::far_jump(address));
            jump
        })
    }
}
