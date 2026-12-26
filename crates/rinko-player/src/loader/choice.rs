//! What a change makes necessary: more than what it holds, because other
//! code and data were made with what it changes.

use std::ops::Range;
use std::sync::Arc;
use std::{ptr, slice};

use crate::links;
use crate::message::{Change, Data, DataKind, Function, Link, Target};
use crate::name::{MapByName, Name, NameMap, NameSet};
use crate::part::Part;

/// A table of functions may grow by this and still be written over in place:
/// 32 functions.
const TABLE_SPARE_BYTES: usize = 256;

/// How much memory a new piece of data gets.
pub fn room_bytes(data: &Data) -> usize {
    data.bytes.len() + if data.kind == DataKind::Table { TABLE_SPARE_BYTES } else { 0 }
}

/// The newest version of everything, by name.
#[derive(Default)]
pub struct Known {
    pub functions: NameMap<KnownFunction>,
    pub data: NameMap<Placed>,
    /// By piece of data: the functions that hold its address.
    ///
    /// This one and `made_with` only grow. A name too many costs a moment,
    /// one too few would leave old values in use.
    linked_by: NameMap<NameSet>,
    /// By function or piece of data: the data whose value was made with it.
    made_with: MapByName<Target, NameSet>,
}

pub struct KnownFunction {
    /// Without its code: that is in its place, and nowhere else.
    pub function: Arc<Function>,
    /// Where that is now. Not its fixed address (`slots`).
    pub code: usize,
    pub code_bytes: usize,
    pub room_bytes: usize,
}

/// Data in its place.
pub struct Placed {
    /// Without the bytes of one that `is_all_in_place`.
    message: Data,
    pub address: usize,
    data_bytes: usize,
    /// `room_bytes` when it was put there.
    room_bytes: usize,
    /// What the program began with. A static that would begin with the same
    /// again keeps what it holds now. Empty for what never stays.
    pub first_value: Vec<u8>,
}

/// Whether the bytes Rinko sent can be read where the data is: nobody writes
/// there later.
fn is_all_in_place(data: &Data) -> bool {
    data.kind == DataKind::Constant && data.init.is_none()
}

/// Whether the new version of such data may go where the old one is.
pub fn can_stay(kind: DataKind) -> bool {
    matches!(kind, DataKind::Static | DataKind::Table)
}

/// What goes in with a change.
#[derive(Default)]
pub struct Choice {
    pub functions: NameMap<Function>,
    /// Each after those its value is made with.
    pub data: Vec<ChosenData>,
}

pub struct ChosenData {
    pub message: Data,
    pub uses: Uses,
    /// Where it stays. `None`: it gets new memory.
    pub stays_at: Option<usize>,
}

/// What a piece of data is made with.
#[derive(Default)]
pub struct Uses {
    /// The function that makes its value, with all that one calls.
    pub functions: NameSet,
    /// Data whose address or value goes into its value.
    pub data: NameSet,
}

impl Known {
    pub fn choose(&self, change: Change) -> Result<Choice, String> {
        let mut functions: NameMap<Function> = change.functions.into_iter().map(|function| (function.name, function)).collect();
        let kept: NameSet = change.kept.into_iter().filter(|name| self.data.contains_key(name)).collect();
        let is_new = |data: &Data| !kept.contains(&data.name) && self.data.get(&data.name).is_none_or(|old| old.whole() != *data);
        let mut data: Vec<Data> = change.data.into_iter().filter(is_new).collect();
        // Those that `data` gets no more.
        let mut chosen: NameSet = data.iter().map(|data| data.name).chain(kept.iter().copied()).collect();

        // From what is new, on to all that was made with it.
        let mut to_follow: Vec<Target> = functions.values().filter(|function| self.is_changed(function)).map(|function| Target::Function(function.name)).collect();
        let mut done: usize = 0;
        loop {
            while let Some(one) = data.get(done) {
                done += 1;
                if !self.data.contains_key(&one.name) {
                    continue;
                }
                if self.stays_at(one)?.is_none() {
                    to_follow.push(Target::Data(one.name));
                } else if one.kind == DataKind::Static {
                    // Who has its address goes on with it. A value made with
                    // its value is out of date.
                    let readers = self.made_with.get(&Target::Data(one.name)).into_iter().flatten().filter(|name| self.data[*name].message.init.is_some());
                    let new: Vec<&Name> = readers.filter(|name| chosen.insert(**name)).collect();
                    data.extend(new.into_iter().map(|name| self.data[name].whole()));
                }
            }
            let Some(new) = to_follow.pop() else { break };
            for name in self.made_with.get(&new).into_iter().flatten() {
                if chosen.insert(*name) {
                    data.push(self.data[name].whole());
                }
            }
            if let Target::Data(name) = &new {
                for name in self.linked_by.get(name).into_iter().flatten() {
                    functions.entry(*name).or_insert_with(|| self.functions[name].whole());
                }
            }
        }

        let data: Vec<ChosenData> = data.into_iter().map(|message| Ok(ChosenData { uses: self.uses_of(&message, &functions), stays_at: self.stays_at(&message)?, message })).collect::<Result<_, String>>()?;
        Ok(Choice { functions, data: sorted_by_use(data) })
    }

    fn is_changed(&self, new: &Function) -> bool {
        self.functions.get(&new.name).is_some_and(|old| old.function.links != new.links || old.whole().code != new.code)
    }

    /// Where the new version of a piece of data goes when that is where the
    /// old one is.
    fn stays_at(&self, new: &Data) -> Result<Option<usize>, String> {
        let Some(old) = self.data.get(&new.name).filter(|old| old.message.kind == new.kind) else { return Ok(None) };
        let does_stay: bool = match new.kind {
            DataKind::Static => old.data_bytes == new.bytes.len() && old.message.align == new.align,
            // A value made before the change has the old address and calls by
            // the new numbers. So a table never moves.
            _ => can_stay(new.kind),
        };
        if does_stay && new.bytes.len() > old.room_bytes {
            return Err(format!("`{}` has too many new functions: start the program again", new.name));
        }
        Ok(does_stay.then_some(old.address))
    }

    fn uses_of(&self, data: &Data, new: &NameMap<Function>) -> Uses {
        let mut uses: Uses = Uses::default();
        let mut to_follow: Vec<Name> = data.init.into_iter().collect();
        for link in &data.links {
            match link.to {
                Target::Data(name) => _ = uses.data.insert(name),
                // It fills each new thread's copy.
                Target::Function(name) if data.kind == DataKind::ThreadLocal => to_follow.push(name),
                _ => {}
            }
        }
        while let Some(name) = to_follow.pop() {
            if !uses.functions.insert(name) {
                continue;
            }
            for link in new.get(&name).or_else(|| self.functions.get(&name).map(|known| &*known.function)).into_iter().flat_map(|function| &function.links) {
                match link.to {
                    // One whose address is taken is not called: a constant's
                    // code can't call through a pointer.
                    Target::Function(name) if links::is_call(link.kind) => to_follow.push(name),
                    Target::Data(name) => _ = uses.data.insert(name),
                    _ => {}
                }
            }
        }
        uses
    }

    /// The newest version of everything as one change, for a program that has
    /// nothing yet.
    pub fn whole(&self) -> Change {
        Change { number: 1, functions: self.functions.values().map(KnownFunction::whole).collect(), data: self.data.values().map(Placed::whole).collect(), ..Change::default() }
    }

    /// Takes the functions whose code lies in one of `ranges` into the change:
    /// they get a new place.
    pub fn add_those_in(&self, choice: &mut Choice, ranges: &[Range<usize>]) {
        for (name, known) in self.functions.iter().filter(|(_, known)| ranges.iter().any(|range| range.contains(&known.code))) {
            choice.functions.entry(*name).or_insert_with(|| known.whole());
        }
    }

    /// The function is in place.
    pub fn insert_function(&mut self, known: KnownFunction) {
        for link in &known.function.links {
            if let Target::Data(name) = link.to {
                self.linked_by.entry(name).or_default().insert(known.function.name);
            }
        }
        self.functions.insert(known.function.name, known);
    }

    /// The data is in place.
    pub fn insert_data(&mut self, mut data: ChosenData, address: usize, first_value: Vec<u8>) {
        let name: Name = data.message.name;
        let made_with = data.uses.functions.into_iter().map(Target::Function).chain(data.uses.data.into_iter().map(Target::Data));
        made_with.for_each(|target| _ = self.made_with.entry(target).or_default().insert(name));
        let room_bytes: usize = match self.data.get(&name) {
            Some(old) if data.stays_at.is_some() => old.room_bytes,
            _ => room_bytes(&data.message),
        };
        let data_bytes: usize = data.message.bytes.len();
        data.message.bytes = if is_all_in_place(&data.message) { Part::default() } else { data.message.bytes.own() };
        self.data.insert(name, Placed { message: data.message, address, data_bytes, room_bytes, first_value });
    }
}

impl KnownFunction {
    /// As Rinko sent it.
    pub fn whole(&self) -> Function {
        // SAFETY: a region with the newest code of a function is not freed, and
        // code is never written over.
        let code: Vec<u8> = unsafe { without_links(self.code, self.code_bytes, &self.function.links) };
        Function { code: code.into(), ..(*self.function).clone() }
    }
}

impl Placed {
    pub fn kind(&self) -> DataKind {
        self.message.kind
    }

    /// As Rinko sent it.
    pub fn whole(&self) -> Data {
        let mut data: Data = self.message.clone();
        if is_all_in_place(&data) {
            // SAFETY: data is never freed, and nobody writes to this one.
            data.bytes = unsafe { without_links(self.address, self.data_bytes, &data.links) }.into();
        }
        data
    }
}

/// The bytes at `address`, with zeros for all that `links` wrote there.
///
/// # Safety
///
/// So many bytes can be read there, and nobody writes to them meanwhile.
unsafe fn without_links(address: usize, count: usize, links: &[Link]) -> Vec<u8> {
    // SAFETY: the caller's word.
    let mut bytes: Vec<u8> = unsafe { slice::from_raw_parts(ptr::with_exposed_provenance(address), count) }.to_vec();
    links.iter().for_each(|link| links::clear_link(&mut bytes, link.at as usize, link.kind));
    bytes
}

/// Puts each piece after those it uses. In a circle, which only addresses can
/// make, any order is right.
fn sorted_by_use(data: Vec<ChosenData>) -> Vec<ChosenData> {
    let index_of: NameMap<usize> = data.iter().enumerate().map(|(index, one)| (one.message.name, index)).collect();
    let mut left: Vec<Option<ChosenData>> = data.into_iter().map(Some).collect();
    let mut sorted: Vec<ChosenData> = Vec::with_capacity(left.len());
    // A piece is taken out of `left` when it is first seen, and goes into
    // `sorted` when everything it uses is there.
    let mut open: Vec<(ChosenData, Vec<usize>)> = Vec::new();
    for first in 0..left.len() {
        let mut next: Option<usize> = Some(first);
        loop {
            if let Some(one) = next.take().and_then(|index| left[index].take()) {
                let uses: Vec<usize> = one.uses.data.iter().filter_map(|name| index_of.get(name).copied()).collect();
                open.push((one, uses));
            }
            let Some((_, uses)) = open.last_mut() else { break };
            next = uses.pop();
            if next.is_none() {
                sorted.extend(open.pop().map(|(one, _)| one));
            }
        }
    }
    sorted
}
