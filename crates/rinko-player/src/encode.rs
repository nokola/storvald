//! Messages as bytes, and back.
//!
//! Written by hand, so that the player brings no crate into the program it is
//! in. Numbers are little-endian; a list or a text starts with its length. A
//! name has its text once in a message, and a number wherever it comes again.

use std::io::{Error, ErrorKind, Read, Write};
use std::sync::Arc;

use crate::message::{Asked, AtPanic, Change, Copied, Data, DataKind, DropAtPanic, FileText, FromPlayer, Function, HeldValue, LineAt, Link, LinkKind, NamedTest, Panic, Target, TestRun, ToPlayer, Unwind};
use crate::name::{Name, NameMap};
use crate::part::Part;

/// A longer frame is a broken one.
const MAX_FRAME_BYTES: u32 = 1 << 30;

/// What was read is no message: what was wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Broken(pub &'static str);

/// Sends a message as one frame: its length in 4 bytes, then its bytes.
pub fn write_frame(to: &mut impl Write, message: &impl Encoded) -> Result<(), Error> {
    let mut frame: Written = Written { bytes: vec![0; 4], ..Written::default() };
    message.write(&mut frame);
    let mut frame: Vec<u8> = frame.bytes;
    let length: u32 = u32::try_from(frame.len() - 4).ok().filter(|length| *length <= MAX_FRAME_BYTES).ok_or_else(|| Error::new(ErrorKind::InvalidData, "the message is too long"))?;
    frame[..4].copy_from_slice(&length.to_le_bytes());
    to.write_all(&frame)
}

/// Waits for the next message. `None`: the other side has ended.
pub fn read_frame<T: Encoded>(from: &mut impl Read) -> Result<Option<T>, Error> {
    let mut length: [u8; 4] = [0; 4];
    if from.read(&mut length[..1])? == 0 {
        return Ok(None);
    }
    from.read_exact(&mut length[1..])?;
    let length: u32 = u32::from_le_bytes(length);
    if length > MAX_FRAME_BYTES {
        return Err(broken(Broken("a frame is too long")));
    }
    // Grows as the bytes come in: a broken length takes no memory.
    let mut bytes: Vec<u8> = Vec::new();
    from.take(length as u64).read_to_end(&mut bytes)?;
    if bytes.len() < length as usize {
        return Err(ErrorKind::UnexpectedEof.into());
    }
    message_from_bytes(bytes).map(Some).map_err(broken)
}

pub fn bytes_from_message(message: &impl Encoded) -> Vec<u8> {
    let mut written = Written::default();
    message.write(&mut written);
    written.bytes
}

/// The message that `bytes` hold, all of them.
pub fn message_from_bytes<T: Encoded>(bytes: Vec<u8>) -> Result<T, Broken> {
    let mut from = Bytes { whole: Arc::new(bytes), at: 0, names: Vec::new() };
    let message: T = T::read(&mut from)?;
    if from.left() == 0 { Ok(message) } else { Err(Broken("bytes are left after the message")) }
}

fn broken(why: Broken) -> Error {
    Error::new(ErrorKind::InvalidData, why.0)
}

/// The part of a message that is written.
#[derive(Default)]
pub struct Written {
    bytes: Vec<u8>,
    /// Each that is in it, with how many there were with it.
    names: NameMap<u32>,
}

/// A message that is read up to `at`.
pub struct Bytes {
    whole: Arc<Vec<u8>>,
    at: usize,
    /// Those that are read, in the order they came in.
    names: Vec<Name>,
}

impl Bytes {
    fn left(&self) -> usize {
        self.whole.len() - self.at
    }

    fn take(&mut self, count: usize) -> Result<&[u8], Broken> {
        let taken: &[u8] = self.whole[self.at..].get(..count).ok_or(Broken("the message ends too early"))?;
        self.at += count;
        Ok(taken)
    }
}

/// What can be sent.
pub trait Encoded: Sized {
    fn write(&self, to: &mut Written);
    fn read(from: &mut Bytes) -> Result<Self, Broken>;

    /// Many of them. `u8` has its own way, which copies them all at once.
    fn write_all(all: &[Self], to: &mut Written) {
        for one in all {
            one.write(to);
        }
    }

    fn read_all(count: usize, from: &mut Bytes) -> Result<Vec<Self>, Broken> {
        // Each takes a byte at least: a broken count takes no memory.
        let mut all: Vec<Self> = Vec::with_capacity(count.min(from.left()));
        for _ in 0..count {
            all.push(Self::read(from)?);
        }
        Ok(all)
    }
}

impl Encoded for u8 {
    fn write(&self, to: &mut Written) {
        to.bytes.push(*self);
    }

    fn read(from: &mut Bytes) -> Result<u8, Broken> {
        Ok(from.take(1)?[0])
    }

    fn write_all(all: &[u8], to: &mut Written) {
        to.bytes.extend_from_slice(all);
    }

    fn read_all(count: usize, from: &mut Bytes) -> Result<Vec<u8>, Broken> {
        Ok(from.take(count)?.to_vec())
    }
}

macro_rules! numbers {
    ($($number:ty)*) => { $(
        impl Encoded for $number {
            fn write(&self, to: &mut Written) {
                to.bytes.extend_from_slice(&self.to_le_bytes());
            }

            fn read(from: &mut Bytes) -> Result<$number, Broken> {
                let mut bytes: [u8; size_of::<$number>()] = Default::default();
                bytes.copy_from_slice(from.take(size_of::<$number>())?);
                Ok(<$number>::from_le_bytes(bytes))
            }
        }
    )* };
}

numbers!(u32 i32 u64 i64);

impl Encoded for bool {
    fn write(&self, to: &mut Written) {
        to.bytes.push(*self as u8);
    }

    fn read(from: &mut Bytes) -> Result<bool, Broken> {
        match u8::read(from)? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Broken("neither yes nor no")),
        }
    }
}

impl<T: Encoded> Encoded for Vec<T> {
    fn write(&self, to: &mut Written) {
        (self.len() as u32).write(to);
        T::write_all(self, to);
    }

    fn read(from: &mut Bytes) -> Result<Vec<T>, Broken> {
        let count: u32 = u32::read(from)?;
        T::read_all(count as usize, from)
    }
}

impl Encoded for String {
    fn write(&self, to: &mut Written) {
        (self.len() as u32).write(to);
        to.bytes.extend_from_slice(self.as_bytes());
    }

    fn read(from: &mut Bytes) -> Result<String, Broken> {
        String::from_utf8(Vec::read(from)?).map_err(|_| Broken("a text is not UTF-8"))
    }
}

impl Encoded for Part {
    fn write(&self, to: &mut Written) {
        (self.len() as u32).write(to);
        to.bytes.extend_from_slice(self);
    }

    fn read(from: &mut Bytes) -> Result<Part, Broken> {
        let count: u32 = u32::read(from)?;
        let start: usize = from.at;
        from.take(count as usize)?;
        Ok(Part::of(&from.whole, start..from.at))
    }
}

impl Encoded for Name {
    fn write(&self, to: &mut Written) {
        let next: u32 = to.names.len() as u32 + 1;
        let number: u32 = *to.names.entry(*self).or_insert(next);
        if number < next {
            return number.write(to);
        }
        0_u32.write(to);
        (self.len() as u32).write(to);
        to.bytes.extend_from_slice(self.as_bytes());
    }

    fn read(from: &mut Bytes) -> Result<Name, Broken> {
        match (u32::read(from)? as usize).checked_sub(1) {
            Some(known) => from.names.get(known).copied().ok_or(Broken("a name comes before its text")),
            None => {
                let length: u32 = u32::read(from)?;
                let text: &str = std::str::from_utf8(from.take(length as usize)?).map_err(|_| Broken("a name is not UTF-8"))?;
                let name: Name = text.into();
                from.names.push(name);
                Ok(name)
            }
        }
    }
}

impl<T: Encoded> Encoded for Option<T> {
    fn write(&self, to: &mut Written) {
        self.is_some().write(to);
        if let Some(value) = self {
            value.write(to);
        }
    }

    fn read(from: &mut Bytes) -> Result<Option<T>, Broken> {
        Ok(if bool::read(from)? { Some(T::read(from)?) } else { None })
    }
}

impl<A: Encoded, B: Encoded> Encoded for (A, B) {
    fn write(&self, to: &mut Written) {
        self.0.write(to);
        self.1.write(to);
    }

    fn read(from: &mut Bytes) -> Result<(A, B), Broken> {
        Ok((A::read(from)?, B::read(from)?))
    }
}

impl<A: Encoded, B: Encoded, C: Encoded> Encoded for (A, B, C) {
    fn write(&self, to: &mut Written) {
        self.0.write(to);
        self.1.write(to);
        self.2.write(to);
    }

    fn read(from: &mut Bytes) -> Result<(A, B, C), Broken> {
        Ok((A::read(from)?, B::read(from)?, C::read(from)?))
    }
}

/// A struct is its fields, one after the other. Also for what Rinko writes
/// to disk.
#[macro_export]
macro_rules! encoded_structs {
    ($($name:ident { $($field:ident),* $(,)? })*) => { $(
        impl $crate::encode::Encoded for $name {
            fn write(&self, to: &mut $crate::encode::Written) {
                $($crate::encode::Encoded::write(&self.$field, to);)*
            }

            fn read(from: &mut $crate::encode::Bytes) -> Result<$name, $crate::encode::Broken> {
                Ok($name { $($field: $crate::encode::Encoded::read(from)?),* })
            }
        }
    )* };
}

encoded_structs! {
    Change { number, functions, data, convert, held, once, kept, allocator }
    HeldValue { function, why }
    Function { name, code, links, libraries, unwind, at_panic, file, lines, copied }
    LineAt { from, within, line }
    Copied { name, file, called_at }
    AtPanic { calls, drops }
    DropAtPanic { at, behind, extra_at, flag_at, function, then }
    Data { name, kind, bytes, align, links, init }
    Link { at, kind, to, add }
    Asked { number, words, folder }
    Panic { message, file, line, calls }
    NamedTest { name, function, is_ignored, should_panic }
    FileText { path, text }
    TestRun { number, name, thread, keeps_prints }
}

/// An enum is the number of its variant, then the variant's fields.
macro_rules! enums {
    ($($name:ident { $($number:literal $variant:ident $(($inside:ident))? $({ $($field:ident),* })?),* })*) => { $(
        impl Encoded for $name {
            fn write(&self, to: &mut Written) {
                match self {
                    $($name::$variant $(($inside))? $({ $($field),* })? => {
                        to.bytes.push($number);
                        $($inside.write(to);)?
                        $($($field.write(to);)*)?
                    })*
                }
            }

            fn read(from: &mut Bytes) -> Result<$name, Broken> {
                Ok(match u8::read(from)? {
                    $($number => {
                        $(let $inside = Encoded::read(from)?;)?
                        $name::$variant $(($inside))? $({ $($field: Encoded::read(from)?),* })?
                    })*
                    _ => return Err(Broken(concat!("no such ", stringify!($name)))),
                })
            }
        }
    )* };
}

enums! {
    ToPlayer { 0 Change(change), 1 Run { name }, 2 Stop, 3 Quit, 4 Ask(asked), 5 Test(test), 6 Tests(tests), 7 FileText(text), 8 TellPrinted { number }, 9 TestsAtOnce { count } }
    FromPlayer { 0 Applied { change, why_not }, 1 Panicked(panic), 2 Finished { name, code, panicked }, 3 ValuesLost { change, why }, 4 Answer { number, text, is_done }, 5 Tested { number, code, panic, printed, micros }, 6 Printed { number, printed }, 7 TestStarted { number }, 8 TooLate(targets) }
    Unwind { 0 None, 1 Windows(bytes), 2 EhFrame { bytes, function_at, cleanup_at } }
    DataKind { 0 Constant, 1 Static, 2 ThreadLocal, 3 Table }
    LinkKind { 0 Absolute64, 1 Relative32, 2 ArmCall26, 3 ArmPage21, 4 ArmLow12 }
    Target { 0 Function(name), 1 Data(name), 2 Compiled(name), 3 Foreign(name), 4 ForeignStatic(name) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change() -> ToPlayer {
        let link: Link = Link { at: 7, kind: LinkKind::Relative32, to: Target::Compiled("_RNvC1a1b".into()), add: -4 };
        let at_panic: AtPanic = AtPanic { calls: vec![(3, 0)], drops: vec![DropAtPanic { at: -8, behind: Some(16), extra_at: None, flag_at: Some(-9), function: "drop".into(), then: None }] };
        ToPlayer::Change(Change {
            number: 9,
            functions: vec![
                Function { name: "app::main".into(), code: vec![1, 2, 3].into(), links: vec![link], libraries: vec!["winmm.dll".into()], unwind: Unwind::Windows(vec![1, 0, 0, 0]), at_panic, file: "src/main.rs".into(), lines: vec![LineAt { from: 0, within: 0, line: 3 }, LineAt { from: 2, within: 1, line: 4 }], copied: vec![Copied { name: "app::draw".into(), file: "src/draw.rs".into(), called_at: (9, 0) }] },
                Function { name: "b".into(), code: Part::default(), links: vec![], libraries: vec![], unwind: Unwind::EhFrame { bytes: vec![4; 40], function_at: 28, cleanup_at: Some((12, 40)) }, at_panic: AtPanic::default(), file: "".into(), lines: vec![], copied: vec![] },
            ],
            data: vec![Data { name: "TITLE".into(), kind: DataKind::Static, bytes: vec![0; 16].into(), align: 8, links: vec![Link { kind: LinkKind::Absolute64, add: i64::MIN, ..link }], init: Some("init of TITLE".into()) }],
            convert: vec!["run app::convert".into()],
            held: vec![HeldValue { function: "app::work".into(), why: "a thread is in it".into() }],
            once: vec![Target::Function("app::play".into()), Target::Data("NAMES".into())],
            kept: vec!["NODE".into()],
            allocator: Some("allocator COUNTING".into()),
        })
    }

    fn every_message() -> (Vec<ToPlayer>, Vec<FromPlayer>) {
        let to: Vec<ToPlayer> = vec![
            change(),
            ToPlayer::Run { name: "app::main".into() },
            ToPlayer::Stop,
            ToPlayer::Quit,
            ToPlayer::Ask(Asked { number: 3, words: vec!["type".into(), "Milk, eggs".into()], folder: "/games".into() }),
            ToPlayer::Test(TestRun { number: 3, name: "run app::adds".into(), thread: "adds".into(), keeps_prints: Some("keep".into()) }),
            ToPlayer::TellPrinted { number: 3 },
            ToPlayer::TestsAtOnce { count: 15 },
            ToPlayer::Tests(vec![NamedTest { name: "adds".into(), function: "run app::adds".into(), is_ignored: true, should_panic: Some("no".into()) }]),
            ToPlayer::FileText(FileText { path: "ui/a.gogo".into(), text: Some("View a {}".into()) }),
            ToPlayer::FileText(FileText { path: "b".into(), text: None }),
        ];
        let from: Vec<FromPlayer> = vec![
            FromPlayer::Applied { change: u64::MAX, why_not: Some("no `wörd`".into()) },
            FromPlayer::Applied { change: 0, why_not: None },
            FromPlayer::ValuesLost { change: 3, why: "no".into() },
            FromPlayer::Panicked(Panic { message: "no".into(), file: "a.rs".into(), line: 5, calls: vec![("f".into(), "a.rs".into(), 5), ("main".into(), "a.rs".into(), 1)] }),
            FromPlayer::Finished { name: "app::main".into(), code: -1, panicked: true },
            FromPlayer::TestStarted { number: 3 },
            FromPlayer::Tested { number: 3, code: 0, panic: None, printed: String::new(), micros: 1 << 40 },
            FromPlayer::Tested { number: 4, code: 101, panic: Some(Panic::default()), printed: "one".into(), micros: 0 },
            FromPlayer::Printed { number: 5, printed: "two".into() },
            FromPlayer::Answer { number: 3, text: "typed".into(), is_done: true },
            FromPlayer::TooLate(vec![Target::Function("app::play".into())]),
        ];
        (to, from)
    }

    #[test]
    fn each_message_comes_back_as_it_was() {
        let (to, from) = every_message();
        let mut sent: Vec<u8> = Vec::new();
        to.iter().for_each(|message| write_frame(&mut sent, message).unwrap());
        let mut arrives: &[u8] = &sent;
        let back: Vec<ToPlayer> = std::iter::from_fn(|| read_frame(&mut arrives).unwrap()).collect();
        assert_eq!(back, to);

        let mut sent: Vec<u8> = Vec::new();
        from.iter().for_each(|message| write_frame(&mut sent, message).unwrap());
        let mut arrives: &[u8] = &sent;
        let back: Vec<FromPlayer> = std::iter::from_fn(|| read_frame(&mut arrives).unwrap()).collect();
        assert_eq!(back, from);
    }

    #[test]
    fn a_frame_cut_short_is_an_error() {
        let mut sent: Vec<u8> = Vec::new();
        write_frame(&mut sent, &change()).unwrap();
        for length in 1..sent.len() {
            assert!(read_frame::<ToPlayer>(&mut &sent[..length]).is_err(), "{length} of {} bytes", sent.len());
        }
    }

    /// Each byte of a message, set to other values: an error or another
    /// message, and never a panic or a gigabyte of memory.
    #[test]
    fn a_broken_frame_is_an_error_and_never_a_panic() {
        let mut bytes: Vec<u8> = bytes_from_message(&change());
        for at in 0..bytes.len() {
            for value in [0, 1, 5, 127, 128, 255] {
                let was: u8 = std::mem::replace(&mut bytes[at], value);
                let _ = message_from_bytes::<ToPlayer>(bytes.clone());
                bytes[at] = was;
            }
        }
        assert_eq!(message_from_bytes::<ToPlayer>(vec![255]), Err(Broken("no such ToPlayer")));
        assert_eq!(message_from_bytes::<ToPlayer>(vec![2, 0]), Err(Broken("bytes are left after the message")));
        assert_eq!(read_frame::<ToPlayer>(&mut &[255, 255, 255, 255, 0][..]).unwrap_err().kind(), ErrorKind::InvalidData);
    }
}
