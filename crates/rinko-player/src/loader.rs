//! Puts changes into the running program: all of one, or nothing of it.
//!
//! New code and data go into new memory first, and nothing that runs can
//! reach them. Then the values of constants and statics are worked out. Only
//! when that went well are the jumps, the tables and the statics written that
//! lead to the new code.

mod choice;
mod code;
#[cfg(all(test, target_arch = "x86_64"))]
pub mod tests;

use std::alloc::{self, Layout};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::{mem, ptr};

use crate::compiled::Found;
use crate::memory::Memory;
use crate::message::{Change, Data, Function, Panic, Target};
use crate::slots::{Slot, Slots};
use crate::unwind::UnwindTable;
use crate::{calls, links, panics};

use choice::{Choice, ChosenData, Known, room_bytes};
use code::{Code, PlacedFunction};

pub struct Program {
    memory: Memory,
    slots: Slots,
    unwind: UnwindTable,
    known: Known,
}

/// Where everything of a change goes, before it is in use.
#[derive(Default)]
struct Places {
    /// The fixed addresses of functions that had none.
    slots: HashMap<String, Slot>,
    /// Functions that make a value of this change call one another through
    /// slots of their own, which lead to copies of the new code (`Early`:
    /// before the change is in place).
    ///
    /// Needed when such a function has an old version, `const fn size()` in
    /// `const AREA: u32 = size() * 2`: its fixed address must lead to the
    /// old code until the whole change goes in.
    early: HashMap<String, Slot>,
    data: HashMap<String, usize>,
    /// What is no live code: compiled, or the system's.
    outside: HashMap<Target, Found>,
}

impl Program {
    pub fn new() -> Result<Program, String> {
        Ok(Program { memory: Memory::reserve()?, slots: Slots::default(), unwind: UnwindTable::new()?, known: Known::default() })
    }

    /// The fixed address of a live function.
    pub fn function(&self, name: &str) -> Option<usize> {
        self.slots.address_of(name)
    }

    /// On an error nothing has changed: the text says why.
    pub fn apply(&mut self, change: Change) -> Result<(), String> {
        let choice: Choice = self.known.choose(change)?;
        let mut places: Places = Places { outside: self.outside_of(&choice)?, ..Places::default() };
        for name in choice.functions.keys() {
            if self.slots.address_of(name).is_none() {
                places.slots.insert(name.clone(), self.slots.take(&mut self.memory)?);
            }
        }
        for name in self.early_functions(&choice) {
            places.early.insert(name, self.slots.take(&mut self.memory)?);
        }
        for data in &choice.data {
            places.data.insert(data.message.name.clone(), self.place_of(data)?);
        }
        let functions: Vec<PlacedFunction> = self.place_code(&choice, &places)?;
        let values: Vec<Vec<u8>> = self.make_values(&choice.data, &places)?;
        self.put_in_use(choice, places, functions, values);
        Ok(())
    }

    /// Finds everything outside of live code that the change names. A name
    /// that is nowhere refuses the change before it has taken any memory.
    fn outside_of(&self, choice: &Choice) -> Result<HashMap<Target, Found>, String> {
        let data: HashSet<&str> = choice.data.iter().map(|data| data.message.name.as_str()).collect();
        let mut outside: HashMap<Target, Found> = HashMap::new();
        let functions_links = choice.functions.values().flat_map(|function| &function.links);
        for link in functions_links.chain(choice.data.iter().flat_map(|data| &data.message.links)) {
            let (found, what, name) = match &link.to {
                to if outside.contains_key(to) => continue,
                Target::Function(name) if choice.functions.contains_key(name) || self.known.functions.contains_key(name) => continue,
                Target::Data(name) if data.contains(name.as_str()) || self.known.data.contains_key(name) => continue,
                Target::Function(name) => (None, "live function", name),
                Target::Data(name) => (None, "live data", name),
                Target::Compiled(name) => (links::find_compiled(name), "compiled function or static", name),
                Target::Foreign(name) => (links::find_foreign(name), "function in the system's libraries", name),
            };
            outside.insert(link.to.clone(), found.ok_or_else(|| format!("there is no {what} `{name}`"))?);
        }
        Ok(outside)
    }

    /// `Places::early`: all functions that make values, when one of them has
    /// an old version.
    fn early_functions(&self, choice: &Choice) -> HashSet<String> {
        let making: HashSet<String> = choice.data.iter().filter(|data| data.message.init.is_some()).flat_map(|data| data.uses.functions.iter().cloned()).collect();
        let has_old_version: bool = making.iter().any(|name| choice.functions.contains_key(name) && self.known.functions.contains_key(name));
        if has_old_version { making } else { HashSet::new() }
    }

    fn newest<'a>(&'a self, choice: &'a Choice, name: &str) -> Option<&'a Arc<Function>> {
        choice.functions.get(name).or_else(|| self.known.functions.get(name))
    }

    fn place_of(&mut self, data: &ChosenData) -> Result<usize, String> {
        let Data { name, align, .. } = &data.message;
        if !align.is_power_of_two() {
            return Err(format!("`{name}` has an alignment of {align}"));
        }
        data.stays_at.map_or_else(|| self.memory.take_data(room_bytes(&data.message), *align as usize), Ok)
    }

    /// Puts the code into its memory. Only new functions and early copies can
    /// be reached after it, and nothing that runs knows those.
    fn place_code(&mut self, choice: &Choice, places: &Places) -> Result<Vec<PlacedFunction>, String> {
        let mut code: Code = Code::new(self.memory.next_code());
        for (name, function) in &choice.functions {
            let address: usize = code.add(function.clone(), false);
            places.slots.get(name).inspect(|slot| slot.point_at(address));
        }
        for (name, slot) in &places.early {
            let function = self.newest(choice, name).ok_or_else(|| format!("there is no live function `{name}`"))?;
            slot.point_at(code.add(function.clone(), true));
        }
        code.link(|target, is_early| self.find(target, places, is_early))?;

        if code.functions.is_empty() {
            return Ok(Vec::new());
        }
        let start: usize = self.memory.take_code(code.bytes.len())?;
        self.memory.write_code(start, &code.bytes)?;
        self.unwind.add(code.functions.iter().map(|one| (one.address, one.function.code.len(), &one.function.unwind)), &mut self.memory)?;
        calls::add(code.functions.iter().map(|one| calls::Placed { start: one.address, function: one.function.clone() }));
        Ok(code.functions)
    }

    fn find(&self, target: &Target, places: &Places, is_early: bool) -> Result<Found, String> {
        let address: Option<usize> = match target {
            Target::Function(name) => places.early.get(name).filter(|_| is_early).or_else(|| places.slots.get(name)).map(|slot| slot.address).or_else(|| self.slots.address_of(name)),
            Target::Data(name) => places.data.get(name).copied().or_else(|| self.known.data.get(name).map(|placed| placed.address)),
            Target::Compiled(_) | Target::Foreign(_) => return places.outside.get(target).copied().ok_or_else(|| format!("{target:?} was not looked for")),
        };
        Ok(Found { address: address.ok_or_else(|| format!("there is no live {target:?}"))?, is_function: matches!(target, Target::Function(_)) })
    }

    /// Works out each value, in order. What is new gets its value at once:
    /// the next one may be made with it.
    fn make_values(&self, data: &[ChosenData], places: &Places) -> Result<Vec<Vec<u8>>, String> {
        let mut values: Vec<Vec<u8>> = Vec::with_capacity(data.len());
        for one in data {
            let Data { name, bytes, align, links, init, .. } = &one.message;
            let address: usize = places.data[name];
            let mut value: Vec<u8> = bytes.clone();
            for link in links {
                if link.at as usize + links::link_bytes(link.kind) > value.len() {
                    return Err(format!("a link of `{name}` is outside of its bytes"));
                }
                let to: usize = self.find(&link.to, places, false)?.address.wrapping_add(link.add as usize);
                links::write_link(&mut value, link.at as usize, address, link.kind, to).map_err(|_| format!("{:?} is too far away for `{name}`", link.to))?;
            }
            if let Some(init) = init {
                let init: usize = self.find(&Target::Function(init.clone()), places, true)?.address;
                run_init(init, &mut value, *align as usize).map_err(|panic| format!("`{name}` has no value: {} ({}:{})", panic.message, panic.file, panic.line))?;
            }
            if one.stays_at.is_none() {
                // SAFETY: `place_of` gave it this memory, and nothing reads it
                // yet.
                unsafe { ptr::copy_nonoverlapping(value.as_ptr(), ptr::with_exposed_provenance_mut(address), value.len()) };
            }
            values.push(value);
        }
        Ok(values)
    }

    /// From here on everything runs the new code. Nothing in here can fail.
    fn put_in_use(&mut self, choice: Choice, places: Places, functions: Vec<PlacedFunction>, values: Vec<Vec<u8>>) {
        for (data, value) in choice.data.into_iter().zip(values) {
            let address: usize = places.data[&data.message.name];
            let had_the_same: bool = self.known.data.get(&data.message.name).is_some_and(|old| old.first_value == value);
            if data.stays_at.is_some() && !had_the_same {
                write_over(address, &value);
            }
            self.known.insert_data(data, address, value);
        }
        for (name, slot) in places.slots.into_iter().chain(places.early) {
            self.slots.add(&name, slot);
        }
        for PlacedFunction { function, address, is_early } in functions {
            if !is_early {
                self.slots.point_all_at(&function.name, address);
                self.known.insert_function(function);
            }
        }
    }
}

/// Has a live function write a value, starting from `value`'s bytes.
///
/// Not in the value's own place, because a static in use must stay as it is
/// when the function panics.
fn run_init(init: usize, value: &mut [u8], align: usize) -> Result<(), Panic> {
    let layout: Layout = Layout::from_size_align(value.len().max(1), align).map_err(|_| Panic { message: "it is too large".into(), ..Panic::default() })?;
    // SAFETY: the piece is as large as the value, and Rinko made the function
    // for a value of this size.
    unsafe {
        let init: extern "C-unwind" fn(*mut u8) = mem::transmute(init);
        let place: *mut u8 = alloc::alloc_zeroed(layout);
        if place.is_null() {
            alloc::handle_alloc_error(layout);
        }
        ptr::copy_nonoverlapping(value.as_ptr(), place, value.len());
        let ended: Result<(), Panic> = panics::caught_quietly(|| init(place));
        ptr::copy_nonoverlapping(place, value.as_mut_ptr(), value.len());
        alloc::dealloc(place, layout);
        ended
    }
}

/// Writes over data that other threads may be reading: each 8 bytes at once,
/// so that nobody reads half an address.
fn write_over(address: usize, value: &[u8]) {
    let (words, rest) = value.as_chunks::<8>();
    // SAFETY: `value` is as long as the data, or fits the room behind it.
    unsafe {
        if address.is_multiple_of(8) {
            for (at, word) in words.iter().enumerate() {
                AtomicU64::from_ptr(ptr::with_exposed_provenance_mut(address + at * 8)).store(u64::from_ne_bytes(*word), Ordering::Release);
            }
            ptr::copy_nonoverlapping(rest.as_ptr(), ptr::with_exposed_provenance_mut(address + words.len() * 8), rest.len());
        } else {
            ptr::copy_nonoverlapping(value.as_ptr(), ptr::with_exposed_provenance_mut(address), value.len());
        }
    }
}
