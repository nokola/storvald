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

use std::alloc::{self, GlobalAlloc, Layout};
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::{mem, ptr, thread};

use crate::compiled::Found;
use crate::memory::Memory;
use crate::message::{Change, Data, DataKind, Function, Panic, Target};
use crate::name::{MapByName, Name, NameMap, NameSet};
use crate::regions::{Kind, Regions};
use crate::slots::{Slot, Slots};
use crate::{allocator, calls, helpers, libraries, links, missing, panics};

use choice::{Choice, ChosenData, Known, KnownFunction, can_stay, room_bytes};
use code::{Code, PlacedFunction};

/// A larger value is worked out on a thread of its own, whose stack fits it.
///
/// Needed because the `const fn` that makes an array has it on its stack, and
/// so does each function that hands it on.
const LARGE_VALUE_BYTES: usize = 256 << 10;

/// How many times such a stack holds the value.
const TIMES_ON_STACK: usize = 32;

pub struct Program {
    memory: Memory,
    regions: Regions,
    slots: Slots,
    known: Known,
    change_count: u64,
}

/// Where everything of a change goes, before it is in use.
#[derive(Default)]
struct Places {
    /// The fixed addresses of functions that had none.
    slots: NameMap<Slot>,
    /// Functions that make a value of this change call one another through
    /// slots of their own, which lead to copies of the new code (`Early`:
    /// before the change is in place).
    ///
    /// Needed when such a function has an old version, `const fn size()` in
    /// `const AREA: u32 = size() * 2`: its fixed address must lead to the
    /// old code until the whole change goes in.
    early: NameMap<Slot>,
    data: NameMap<usize>,
    /// What is no live code: compiled, or the system's.
    outside: MapByName<Target, Found>,
}

impl Program {
    pub fn new() -> Result<Program, String> {
        let memory: Memory = Memory::reserve()?;
        Ok(Program { regions: Regions::new(&memory), memory, slots: Slots::default(), known: Known::default(), change_count: 0 })
    }

    /// The fixed address of a live function.
    pub fn function(&self, name: &str) -> Option<usize> {
        self.slots.address_of(name.into())
    }

    /// Whether a static holds something else than it began with. Of a
    /// `#[thread_local]` one: whether this thread has used it.
    pub fn has_other_value(&self, name: &Name) -> bool {
        self.known.data.get(name).is_some_and(|known| match known.kind() {
            DataKind::ThreadLocal => helpers::has_copy(known.address),
            // SAFETY: it lies there, as long as it was at first. Another thread can
            // write to it meanwhile: then it is another value anyway.
            _ => known.first_value.iter().enumerate().any(|(at, byte)| unsafe { ptr::with_exposed_provenance::<u8>(known.address + at).read_volatile() } != *byte),
        })
    }

    /// How many changes went in.
    pub fn change_count(&self) -> u64 {
        self.change_count
    }

    /// All that is in, as one change for another program.
    pub fn whole(&self) -> Change {
        self.known.whole()
    }

    /// On an error nothing has changed: the text says why.
    pub fn apply(&mut self, mut change: Change) -> Result<(), String> {
        let allocator: Option<String> = change.allocator.take();
        self.put_in(change)?;
        match allocator {
            Some(name) => self.use_allocator(&name),
            None => {
                allocator::stay_with_system();
                Ok(())
            }
        }
    }

    fn use_allocator(&self, name: &str) -> Result<(), String> {
        let write: usize = self.function(name).ok_or_else(|| format!("there is no live function `{name}`"))?;
        let mut own: Option<&'static dyn GlobalAlloc> = None;
        // SAFETY: Rinko names only a function of this shape here. A reference
        // looks the same with and without the `Option`.
        unsafe { mem::transmute::<usize, extern "C-unwind" fn(*mut Option<&'static dyn GlobalAlloc>)>(write)(&raw mut own) };
        allocator::use_live(own.ok_or_else(|| format!("`{name}` gives no allocator"))?)
    }

    fn put_in(&mut self, change: Change) -> Result<(), String> {
        change.functions.iter().flat_map(|function| &function.libraries).copied().collect::<NameSet>().into_iter().for_each(libraries::load);
        let mut choice: Choice = self.known.choose(change)?;
        self.free_old_code(&mut choice);
        let early: NameSet = self.early_functions(&choice);
        let mut places: Places = Places { outside: self.outside_of(&choice, &early)?, ..Places::default() };
        for name in choice.functions.keys() {
            if self.slots.address_of(*name).is_none() {
                places.slots.insert(*name, self.slots.take(&mut self.memory, &mut self.regions)?);
            }
        }
        for name in early {
            let slot: Slot = self.slots.early(name).map_or_else(|| self.slots.take(&mut self.memory, &mut self.regions), Ok)?;
            places.early.insert(name, slot);
        }
        for data in &choice.data {
            places.data.insert(data.message.name, self.place_of(data)?);
        }
        let ended: Result<(), String> = self.place_code(&mut choice, &places).and_then(|functions| {
            let values: Vec<Vec<u8>> = self.make_values(&choice.data, &places)?;
            self.put_in_use(choice, &places, functions, values);
            self.change_count += 1;
            Ok(())
        });
        // On an error too: they lead to code that is not in use now.
        for (name, slot) in places.early {
            self.slots.keep_early(name, slot);
        }
        ended
    }

    /// Before a region gets full: frees those that nothing uses, and has the
    /// last functions of others move out, with this change.
    fn free_old_code(&mut self, choice: &mut Choice) {
        if self.regions.have_room(Kind::Functions, Code::size_limit(choice.functions.values())) {
            return;
        }
        let newest = self.known.functions.values().map(|known| (known.code, known.room_bytes));
        let nearly_empty: Vec<Range<usize>> = self.regions.free_unused(newest, &self.memory);
        self.known.add_those_in(choice, &nearly_empty);
    }

    /// Finds everything outside of live code that the change names, or an
    /// `early` function that gets a copy. A name that is nowhere refuses the
    /// change before it has taken any memory, but for a C function's.
    fn outside_of(&self, choice: &Choice, early: &NameSet) -> Result<MapByName<Target, Found>, String> {
        let data: NameSet = choice.data.iter().map(|data| data.message.name).collect();
        let mut outside: MapByName<Target, Found> = MapByName::default();
        let copied = early.iter().filter_map(|name| self.known.functions.get(name)).map(|known| &*known.function);
        let is_live = |function: &Name| choice.functions.contains_key(function) || self.known.functions.contains_key(function);
        if let Some(drop) = choice.functions.values().flat_map(|function| &function.at_panic.drops).find(|drop| !is_live(&drop.function)) {
            return Err(format!("there is no live function `{}`", drop.function));
        }
        let of_functions = choice.functions.values().chain(copied).flat_map(|function| function.links.iter().map(|link| (link, function.libraries.as_slice())));
        let of_data = choice.data.iter().flat_map(|data| &data.message.links).map(|link| (link, [].as_slice()));
        for (link, libraries) in of_functions.chain(of_data) {
            let (found, what, name) = match &link.to {
                to if outside.contains_key(to) => continue,
                Target::Function(name) if is_live(name) => continue,
                Target::Data(name) if data.contains(name) || self.known.data.contains_key(name) => continue,
                Target::Function(name) => (None, "live function", name),
                Target::Data(name) => (None, "live data", name),
                Target::Compiled(name) => (links::find_compiled(name), "compiled function or static", name),
                Target::Foreign(name) => (links::find_foreign(name, libraries).or_else(|| Some(Found { address: missing::stand_in_for(name)?, is_function: true })), "function in the system's libraries", name),
                Target::ForeignStatic(name) => (links::find_foreign(name, libraries), "static in the system's libraries", name),
            };
            outside.insert(link.to, found.ok_or_else(|| format!("there is no {what} `{name}`"))?);
        }
        Ok(outside)
    }

    /// `Places::early`: all functions that make values, when one of them has
    /// an old version.
    fn early_functions(&self, choice: &Choice) -> NameSet {
        let making: NameSet = choice.data.iter().filter(|data| data.message.init.is_some()).flat_map(|data| data.uses.functions.iter().copied()).collect();
        let has_old_version: bool = making.iter().any(|name| choice.functions.contains_key(name) && self.known.functions.contains_key(name));
        if has_old_version { making } else { NameSet::default() }
    }

    fn newest(&self, choice: &Choice, name: Name) -> Option<Function> {
        choice.functions.get(&name).cloned().or_else(|| self.known.functions.get(&name).map(KnownFunction::whole))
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
    ///
    /// Takes the functions out of `choice`.
    fn place_code(&mut self, choice: &mut Choice, places: &Places) -> Result<Vec<PlacedFunction>, String> {
        let early: Vec<(Slot, Function)> = places.early.iter().filter_map(|(name, slot)| Some((*slot, self.newest(choice, *name)?))).collect();
        let size_limit: usize = Code::size_limit(choice.functions.values().chain(early.iter().map(|(_, function)| function)));
        if size_limit == 0 {
            return Ok(Vec::new());
        }
        let mut code: Code = Code::new(self.regions.next(Kind::Functions, size_limit)?, size_limit);
        for (name, function) in mem::take(&mut choice.functions) {
            let address: usize = code.add(function, false)?;
            places.slots.get(&name).inspect(|slot| slot.point_at(address));
        }
        for (slot, function) in early {
            slot.point_at(code.add(function, true)?);
        }
        code.link(|target, is_early| self.find(target, places, is_early))?;

        self.regions.put(Kind::Functions, &code.bytes, &code.with_unwind_data(), &self.memory)?;
        calls::add(code.functions.iter().map(|one| calls::Placed { start: one.address, code_bytes: one.code_bytes, function: one.function.clone() }));
        Ok(code.functions)
    }

    fn find(&self, target: &Target, places: &Places, is_early: bool) -> Result<Found, String> {
        let address: Option<usize> = match target {
            Target::Function(name) => places.early.get(name).filter(|_| is_early).or_else(|| places.slots.get(name)).map(|slot| slot.address).or_else(|| self.slots.address_of(*name)),
            Target::Data(name) => places.data.get(name).copied().or_else(|| self.known.data.get(name).map(|placed| placed.address)),
            Target::Compiled(_) | Target::Foreign(_) | Target::ForeignStatic(_) => return places.outside.get(target).copied().ok_or_else(|| format!("{target:?} was not looked for")),
        };
        Ok(Found { address: address.ok_or_else(|| format!("there is no live {target:?}"))?, is_function: matches!(target, Target::Function(_)) })
    }

    /// Works out each value, in order. The next one may be made with it, so it
    /// is in its place at once: also that of a static in use, which gets what it
    /// held back when a later value can't be made. Returns the values of what
    /// `can_stay`, and an empty one for each of the others.
    fn make_values(&self, data: &[ChosenData], places: &Places) -> Result<Vec<Vec<u8>>, String> {
        let mut held: Vec<(usize, Vec<u8>)> = Vec::new();
        let values: Result<Vec<Vec<u8>>, String> = self.make_each_value(data, places, &mut held);
        if values.is_err() {
            held.into_iter().rev().for_each(|(address, value)| write_over(address, &value));
        }
        values
    }

    /// `held`: gets the statics in use that were written over, each with what
    /// was there.
    fn make_each_value(&self, data: &[ChosenData], places: &Places, held: &mut Vec<(usize, Vec<u8>)>) -> Result<Vec<Vec<u8>>, String> {
        let is_read: NameSet = data.iter().filter(|one| one.message.init.is_some()).flat_map(|one| &one.uses.data).copied().collect();
        let mut values: Vec<Vec<u8>> = Vec::with_capacity(data.len());
        for one in data {
            let Data { name, bytes, align, links, init, .. } = &one.message;
            let address: usize = places.data[name];
            let mut value: Vec<u8> = bytes.to_vec();
            for link in links {
                if link.at as usize + links::link_bytes(link.kind) > value.len() {
                    return Err(format!("a link of `{name}` is outside of its bytes"));
                }
                let to: usize = self.find(&link.to, places, false)?.address.wrapping_add(link.add as usize);
                links::write_link(&mut value, link.at as usize, address, link.kind, to).map_err(|_| format!("{:?} is too far away for `{name}`", link.to))?;
            }
            if let Some(init) = init {
                let init: usize = self.find(&Target::Function(*init), places, true)?.address;
                run_init(init, &mut value, *align as usize).map_err(|panic| format!("`{name}` has no value: {} ({}:{})", panic.message, panic.file, panic.line))?;
            }
            if one.stays_at.is_none() {
                // SAFETY: `place_of` gave it this memory, and nothing reads it
                // yet.
                unsafe { ptr::copy_nonoverlapping(value.as_ptr(), ptr::with_exposed_provenance_mut(address), value.len()) };
            } else if one.message.kind == DataKind::Static && is_read.contains(name) && self.known.data[name].first_value != value {
                let mut was: Vec<u8> = vec![0; value.len()];
                // SAFETY: a static stays only where its size does.
                unsafe { ptr::copy_nonoverlapping(ptr::with_exposed_provenance(address), was.as_mut_ptr(), was.len()) };
                held.push((address, was));
                write_over(address, &value);
            }
            values.push(if can_stay(one.message.kind) { value } else { Vec::new() });
        }
        Ok(values)
    }

    /// From here on everything runs the new code. Nothing in here can fail.
    fn put_in_use(&mut self, choice: Choice, places: &Places, functions: Vec<PlacedFunction>, values: Vec<Vec<u8>>) {
        for (data, value) in choice.data.into_iter().zip(values) {
            let address: usize = places.data[&data.message.name];
            let had_the_same: bool = self.known.data.get(&data.message.name).is_some_and(|old| old.first_value == value);
            if data.stays_at.is_some() && !had_the_same {
                write_over(address, &value);
            }
            self.known.insert_data(data, address, value);
        }
        for PlacedFunction { function, address, code_bytes, room_bytes, is_early, .. } in functions {
            if !is_early {
                self.slots.point_at(function.name, address, places.slots.get(&function.name).copied());
                self.known.insert_function(KnownFunction { function, code: address, code_bytes, room_bytes });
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
        let address: usize = place.expose_provenance();
        let work = || panics::caught_quietly(|| init(ptr::with_exposed_provenance_mut(address)));
        let ended: Result<(), Panic> = match value.len() > LARGE_VALUE_BYTES {
            true => on_large_stack(value.len().saturating_mul(TIMES_ON_STACK), work),
            false => work(),
        };
        ptr::copy_nonoverlapping(place, value.as_mut_ptr(), value.len());
        alloc::dealloc(place, layout);
        ended
    }
}

/// An error too: the system has no room for such a stack.
fn on_large_stack(stack_bytes: usize, work: impl FnOnce() -> Result<(), Panic> + Send) -> Result<(), Panic> {
    let no_thread = |why: String| Panic { message: format!("no thread for it: {why}"), ..Panic::default() };
    thread::scope(|scope| {
        let thread = thread::Builder::new().stack_size(stack_bytes).spawn_scoped(scope, work).map_err(|why| no_thread(why.to_string()))?;
        thread.join().unwrap_or_else(|_| Err(no_thread("it ended".into())))
    })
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
