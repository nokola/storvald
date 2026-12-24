//! The machine code of one change, put together before it goes to its place.

use std::collections::HashMap;
use std::mem;
use std::sync::Arc;

use crate::cleanup;
use crate::compiled::Found;
use crate::links::{self, FAR_JUMP_BYTES};
use crate::message::{Function, LinkKind, Target, Unwind};
use crate::part::Part;
use crate::regions::Room;
use crate::unwind::{self, Around};

/// Processors like a function to start here.
const FUNCTION_ALIGN: usize = 16;

/// Functions one behind the other, each with its unwind data, then the jumps
/// they need to reach what is far away.
pub struct Code {
    region: usize,
    start: usize,
    pub bytes: Vec<u8>,
    pub functions: Vec<PlacedFunction>,
    /// By where it goes: where the jump is.
    far_jumps: HashMap<usize, usize>,
}

pub struct PlacedFunction {
    /// Without its code.
    pub function: Arc<Function>,
    pub address: usize,
    pub code_bytes: usize,
    /// How much room it takes, with its unwind data and what is left free
    /// before it.
    pub room_bytes: usize,
    /// Where its unwind data is. `None`: it has none.
    unwind_at: Option<usize>,
    /// Where the list of what a panic drops is, at the unwind data's end.
    list_at: usize,
    /// A copy that runs before the change is in place (`Places::early`).
    pub is_early: bool,
}

impl Code {
    /// `room`: where the bytes will go. `size_limit`: how many there will be at
    /// most.
    pub fn new(room: Room, size_limit: usize) -> Code {
        Code { region: room.region, start: room.at, bytes: Vec::with_capacity(size_limit), functions: Vec::new(), far_jumps: HashMap::new() }
    }

    /// How much room these functions take at most.
    pub fn size_limit<'a>(functions: impl Iterator<Item = &'a Function>) -> usize {
        functions
            .map(|function| {
                let unwind_bytes: usize = match &function.unwind {
                    Unwind::None => 0,
                    Unwind::Windows(bytes) | Unwind::EhFrame { bytes, .. } => bytes.len() + cleanup::list_bytes(&function.at_panic) + unwind::EXTRA_BYTES,
                };
                // Each part starts at a place it likes, and each link can need
                // a jump.
                let bytes: usize = function.code.len() + unwind_bytes + 2 * FUNCTION_ALIGN + function.links.len() * FAR_JUMP_BYTES;
                if function.at_panic.calls.is_empty() { bytes } else { bytes + FAR_JUMP_BYTES }
            })
            .sum()
    }

    /// Adds a function, without its links. Returns its address.
    pub fn add(&mut self, mut function: Function, is_early: bool) -> Result<usize, String> {
        let code: Part = mem::take(&mut function.code);
        let bytes_before: usize = self.bytes.len();
        let address: usize = self.next_at(FUNCTION_ALIGN);
        self.bytes.extend_from_slice(&code);
        let list: Vec<u8> = cleanup::list_of(&function.at_panic)?;
        let handler: usize = if list.is_empty() { 0 } else { self.far_jump_to(unwind::clean_up as *const () as usize) };
        let around = Around { region: self.region, function: address, data: self.next_at(unwind::DATA_ALIGN), handler };
        let unwind_data: Vec<u8> = unwind::data_of(&function.unwind, &list, &around)?;
        let unwind_at: Option<usize> = (!unwind_data.is_empty()).then_some(around.data);
        self.bytes.extend_from_slice(&unwind_data);
        let list_at: usize = self.start + self.bytes.len() - list.len();
        let room_bytes: usize = self.bytes.len() - bytes_before;
        self.functions.push(PlacedFunction { function: Arc::new(function), address, code_bytes: code.len(), room_bytes, unwind_at, list_at, is_early });
        Ok(address)
    }

    /// The address of the next byte, after some zeros.
    fn next_at(&mut self, align: usize) -> usize {
        self.bytes.resize(self.bytes.len().next_multiple_of(align), 0);
        self.start + self.bytes.len()
    }

    /// Start, size and the place of the unwind data, of each that has some.
    pub fn with_unwind_data(&self) -> Vec<(usize, usize, usize)> {
        self.functions.iter().filter_map(|one| Some((one.address, one.code_bytes, one.unwind_at?))).collect()
    }

    /// Writes every function's links. `find`: the address of a target, for an
    /// early copy or not.
    pub fn link(&mut self, find: impl Fn(&Target, bool) -> Result<Found, String>) -> Result<(), String> {
        for index in 0..self.functions.len() {
            let PlacedFunction { function, address, code_bytes, list_at, is_early, .. } = &self.functions[index];
            let (function, address, code_bytes, list_at, is_early) = (function.clone(), *address, *code_bytes, *list_at, *is_early);
            for link in &function.links {
                if link.at as usize + links::link_bytes(link.kind) > code_bytes {
                    return Err(format!("a link of `{}` is outside of its code", function.name));
                }
                let found: Found = find(&link.to, is_early)?;
                self.write_link(address - self.start + link.at as usize, link.kind, found, link.add).map_err(|_| format!("{:?} is too far away for `{}`", link.to, function.name))?;
            }
            for (index, drop) in function.at_panic.drops.iter().enumerate() {
                let found: Found = find(&Target::Function(drop.function), is_early)?;
                let at: usize = list_at - self.start + cleanup::function_at(&function.at_panic, index);
                self.bytes[at..at + size_of::<usize>()].copy_from_slice(&found.address.to_ne_bytes());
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
        if let Some(jump) = self.far_jumps.get(&address) {
            return *jump;
        }
        let jump: usize = self.next_at(FAR_JUMP_BYTES);
        self.bytes.extend_from_slice(&links::far_jump(address));
        self.far_jumps.insert(address, jump);
        jump
    }
}
