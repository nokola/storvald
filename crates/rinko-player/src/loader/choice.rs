//! What a change makes necessary: more than what it holds, because other
//! code and data were made with what it changes.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use crate::links;
use crate::message::{Change, Data, DataKind, Function, Target};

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
    pub functions: HashMap<String, KnownFunction>,
    pub data: HashMap<String, Placed>,
    /// By piece of data: the functions that hold its address.
    ///
    /// This one and `made_with` only grow. A name too many costs a moment,
    /// one too few would leave old values in use.
    linked_by: HashMap<String, HashSet<String>>,
    /// By function or piece of data: the data whose value was made with it.
    made_with: HashMap<Target, HashSet<String>>,
}

pub struct KnownFunction {
    pub function: Arc<Function>,
    /// Where its code is now. Not its fixed address (`slots`).
    pub code: usize,
    pub room_bytes: usize,
}

/// Data in its place.
pub struct Placed {
    pub message: Data,
    pub address: usize,
    /// `room_bytes` when it was put there.
    room_bytes: usize,
    /// What the program began with. A static that would begin with the same
    /// again keeps what it holds now.
    pub first_value: Vec<u8>,
}

/// What goes in with a change.
#[derive(Default)]
pub struct Choice {
    pub functions: HashMap<String, Arc<Function>>,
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
    pub functions: HashSet<String>,
    /// Data whose address or value goes into its value.
    pub data: HashSet<String>,
}

impl Known {
    pub fn choose(&self, change: Change) -> Result<Choice, String> {
        let mut functions: HashMap<String, Arc<Function>> = change.functions.into_iter().map(|function| (function.name.clone(), Arc::new(function))).collect();
        let mut data: Vec<Data> = change.data.into_iter().filter(|data| self.data.get(&data.name).is_none_or(|old| old.message != *data)).collect();
        let mut chosen: HashSet<String> = data.iter().map(|data| data.name.clone()).collect();

        // From what is new, on to all that was made with it.
        let mut to_follow: Vec<Target> = functions.values().filter(|function| self.is_changed(function)).map(|function| Target::Function(function.name.clone())).collect();
        let mut done: usize = 0;
        loop {
            while let Some(one) = data.get(done) {
                done += 1;
                let Some(old) = self.data.get(&one.name) else { continue };
                if self.stays_at(one)?.is_none() {
                    to_follow.push(Target::Data(old.message.name.clone()));
                } else if one.kind == DataKind::Static {
                    // Who has its address goes on with it. A value made with
                    // its value is out of date.
                    let readers = self.made_with.get(&Target::Data(old.message.name.clone())).into_iter().flatten().filter(|name| self.data[*name].message.init.is_some());
                    let new: Vec<&String> = readers.filter(|name| chosen.insert((*name).clone())).collect();
                    data.extend(new.into_iter().map(|name| self.data[name].message.clone()));
                }
            }
            let Some(new) = to_follow.pop() else { break };
            for name in self.made_with.get(&new).into_iter().flatten() {
                if chosen.insert(name.clone()) {
                    data.push(self.data[name].message.clone());
                }
            }
            if let Target::Data(name) = &new {
                for name in self.linked_by.get(name).into_iter().flatten() {
                    functions.entry(name.clone()).or_insert_with(|| self.functions[name].function.clone());
                }
            }
        }

        let data: Vec<ChosenData> = data.into_iter().map(|message| Ok(ChosenData { uses: self.uses_of(&message, &functions), stays_at: self.stays_at(&message)?, message })).collect::<Result<_, String>>()?;
        Ok(Choice { functions, data: sorted_by_use(data) })
    }

    fn is_changed(&self, new: &Function) -> bool {
        self.functions.get(&new.name).is_some_and(|old| old.function.code != new.code || old.function.links != new.links)
    }

    /// Where the new version of a piece of data goes when that is where the
    /// old one is.
    fn stays_at(&self, new: &Data) -> Result<Option<usize>, String> {
        let Some(old) = self.data.get(&new.name).filter(|old| old.message.kind == new.kind) else { return Ok(None) };
        let does_stay: bool = match new.kind {
            DataKind::Constant | DataKind::ThreadLocal => false,
            DataKind::Static => old.message.bytes.len() == new.bytes.len() && old.message.align == new.align,
            // A value made before the change has the old address and calls by
            // the new numbers. So a table never moves.
            DataKind::Table => true,
        };
        if does_stay && new.bytes.len() > old.room_bytes {
            return Err(format!("`{}` has too many new functions: start the program again", new.name));
        }
        Ok(does_stay.then_some(old.address))
    }

    fn uses_of(&self, data: &Data, new: &HashMap<String, Arc<Function>>) -> Uses {
        let mut uses: Uses = Uses::default();
        let mut to_follow: Vec<&str> = data.init.as_deref().into_iter().collect();
        for link in &data.links {
            match &link.to {
                Target::Data(name) => _ = uses.data.insert(name.clone()),
                // It fills each new thread's copy.
                Target::Function(name) if data.kind == DataKind::ThreadLocal => to_follow.push(name),
                _ => {}
            }
        }
        while let Some(name) = to_follow.pop() {
            if !uses.functions.insert(name.to_owned()) {
                continue;
            }
            for link in new.get(name).or_else(|| self.functions.get(name).map(|known| &known.function)).into_iter().flat_map(|function| &function.links) {
                match &link.to {
                    // One whose address is taken is not called: a constant's
                    // code can't call through a pointer.
                    Target::Function(name) if links::is_call(link.kind) => to_follow.push(name),
                    Target::Data(name) => _ = uses.data.insert(name.clone()),
                    _ => {}
                }
            }
        }
        uses
    }

    /// The newest version of everything as one change, for a program that has
    /// nothing yet.
    pub fn whole(&self) -> Change {
        let functions = self.functions.values().map(|known| (*known.function).clone()).collect();
        Change { number: 1, functions, data: self.data.values().map(|placed| placed.message.clone()).collect(), ..Change::default() }
    }

    /// Takes the functions whose code lies in one of `ranges` into the change:
    /// they get a new place.
    pub fn add_those_in(&self, choice: &mut Choice, ranges: &[Range<usize>]) {
        for (name, known) in self.functions.iter().filter(|(_, known)| ranges.iter().any(|range| range.contains(&known.code))) {
            choice.functions.entry(name.clone()).or_insert_with(|| known.function.clone());
        }
    }

    /// The function is in place.
    pub fn insert_function(&mut self, function: Arc<Function>, code: usize, room_bytes: usize) {
        for link in &function.links {
            if let Target::Data(name) = &link.to {
                self.linked_by.entry(name.clone()).or_default().insert(function.name.clone());
            }
        }
        self.functions.insert(function.name.clone(), KnownFunction { function, code, room_bytes });
    }

    /// The data is in place.
    pub fn insert_data(&mut self, data: ChosenData, address: usize, first_value: Vec<u8>) {
        let name: String = data.message.name.clone();
        let made_with = data.uses.functions.into_iter().map(Target::Function).chain(data.uses.data.into_iter().map(Target::Data));
        made_with.for_each(|target| _ = self.made_with.entry(target).or_default().insert(name.clone()));
        let room_bytes: usize = match self.data.get(&name) {
            Some(old) if data.stays_at.is_some() => old.room_bytes,
            _ => room_bytes(&data.message),
        };
        self.data.insert(name, Placed { message: data.message, address, room_bytes, first_value });
    }
}

/// Puts each piece after those it uses. In a circle, which only addresses can
/// make, any order is right.
fn sorted_by_use(data: Vec<ChosenData>) -> Vec<ChosenData> {
    let index_of: HashMap<String, usize> = data.iter().enumerate().map(|(index, one)| (one.message.name.clone(), index)).collect();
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
