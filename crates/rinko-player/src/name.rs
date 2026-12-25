//! Names of functions and data.
//!
//! The code of a large program names 30,000 of them 150,000 times, and most
//! have a hundred letters. So each text is in memory once, for as long as the
//! process runs, and a name is no more than its address: to copy, compare or
//! look one up reads no text.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::ops::Deref;
use std::ptr;
use std::sync::{Mutex, PoisonError};

use crate::allocator;
use crate::compiled::hash_of;

#[derive(Clone, Copy)]
pub struct Name(&'static Text);

struct Text {
    /// Its `hash_of`, or one of the next numbers where another text has that:
    /// no two have the same.
    number: u64,
    text: Box<str>,
}

/// Several, so that threads which make code seldom wait for one another.
const PART_COUNT: usize = 16;

/// All names there are, by number.
static NAMES: [Names; PART_COUNT] = [const { Mutex::new(HashMap::with_hasher(BuildHasherDefault::new())) }; PART_COUNT];

type Names = Mutex<MapByName<u64, Name>>;

pub type NameMap<T> = MapByName<Name, T>;
pub type NameSet = HashSet<Name, BuildHasherDefault<NumberHasher>>;

/// `K`: a `Name`, something with one in it, or its number.
pub type MapByName<K, T> = HashMap<K, T, BuildHasherDefault<NumberHasher>>;

/// By bits that a map does not look at.
fn part_of(number: u64) -> &'static Names {
    &NAMES[(number >> 32) as usize % PART_COUNT]
}

impl Name {
    pub fn of(text: &str) -> Name {
        let mut number: u64 = hash_of(text);
        let mut names = part_of(number).lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            match names.get(&number) {
                Some(name) if &**name == text => return *name,
                Some(_) => number = number.wrapping_add(1),
                None => break,
            }
        }
        // They stay for good, and an allocator of the program's own may count
        // what it gives.
        allocator::with_system(|| {
            let name = Name(Box::leak(Box::new(Text { number, text: text.into() })));
            names.insert(number, name);
            name
        })
    }

    pub fn as_str(self) -> &'static str {
        &self.0.text
    }
}

/// What Rinko puts before the 8 digits that tell two versions of a function
/// apart: `app::draw with 1a2b3c4d`.
pub const MARK: &str = " with ";

/// The name as a person knows it.
pub fn without_marks(name: &str) -> String {
    const DIGITS: usize = 8;
    let mut parts = name.split(MARK);
    let mut shown: String = parts.next().unwrap_or_default().to_string();
    for part in parts {
        match part.split_at_checked(DIGITS) {
            Some((digits, rest)) if digits.bytes().all(|digit| digit.is_ascii_hexdigit()) => shown.push_str(rest),
            _ => shown.extend([MARK, part]),
        }
    }
    shown
}

impl Deref for Name {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0.text
    }
}

impl From<&str> for Name {
    fn from(text: &str) -> Name {
        Name::of(text)
    }
}

impl From<String> for Name {
    fn from(text: String) -> Name {
        Name::of(&text)
    }
}

impl From<&String> for Name {
    fn from(text: &String) -> Name {
        Name::of(text)
    }
}

/// The empty one.
impl Default for Name {
    fn default() -> Name {
        Name::of("")
    }
}

impl fmt::Display for Name {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), to)
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), to)
    }
}

impl PartialEq for Name {
    fn eq(&self, other: &Name) -> bool {
        ptr::eq(self.0, other.0)
    }
}

impl Eq for Name {}

impl PartialEq<str> for Name {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for Name {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

/// Not the address: a number made of names can be kept in a file, and compared
/// in another process. At worst it is another there.
impl Hash for Name {
    fn hash<H: Hasher>(&self, to: &mut H) {
        to.write_u64(self.0.number);
    }
}

/// By their texts.
impl Ord for Name {
    fn cmp(&self, other: &Name) -> Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl PartialOrd for Name {
    fn partial_cmp(&self, other: &Name) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// For keys with a `Name` in them, whose number is a hash already.
#[derive(Default)]
pub struct NumberHasher(u64);

impl Hasher for NumberHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write_u64(&mut self, number: u64) {
        self.0 = self.0.rotate_left(5) ^ number;
    }

    /// Which kind of `Target` it is.
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = self.0.rotate_left(5) ^ *byte as u64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_has_one_name_in_all_threads() {
        let names = || std::thread::spawn(|| (0..1000).map(|at| Name::of(&format!("name {at}"))).collect::<Vec<Name>>());
        let (first, second) = (names(), names());
        let (first, second): (Vec<Name>, Vec<Name>) = (first.join().unwrap(), second.join().unwrap());
        assert_eq!(first, second);
        assert_eq!(first.iter().collect::<HashSet<_>>().len(), 1000);
        assert_eq!(first[7], "name 7");
        assert_eq!((Name::default(), Name::of("b") > Name::of("a")), (Name::of(""), true));
    }

    #[test]
    fn a_person_sees_no_marks() {
        assert_eq!(without_marks("app::draw with 1a2b3c4d"), "app::draw");
        assert_eq!(without_marks("core::iter::Map<A, app::main::{closure#0} with 00000001>::next with ffffffff"), "core::iter::Map<A, app::main::{closure#0}>::next");
        assert_eq!(without_marks("app::draw of `self` by address"), "app::draw of `self` by address");
    }

    /// A number that is taken, as if another text had the same hash.
    #[test]
    fn two_texts_with_one_hash_are_two_names() {
        let taken: Name = Name::of("this one was here first");
        part_of(hash_of("another")).lock().unwrap().insert(hash_of("another"), taken);
        let another: Name = Name::of("another");
        assert_eq!((another.as_str(), Name::of("another"), Name::of("this one was here first")), ("another", another, taken));
        assert_ne!(another, taken);
    }
}
