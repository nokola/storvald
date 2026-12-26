//! What Rinko and the player say to each other.
//!
//! Rinko, in its own process, makes machine code and sends it. The player, in
//! the running program, puts it in place and answers. Both are of one version
//! (`VERSION`), so nothing here has to stay readable by an older one.

use crate::name::Name;
use crate::part::Part;

/// Which messages there are, and how they become bytes, as one number: both
/// sides have to have the same.
///
/// Made of the source that says it, so that nobody has to remember to raise it.
pub const VERSION: u32 = number_of(include_bytes!("encode.rs"), number_of(include_bytes!("message.rs"), 0x811c_9dc5));

/// What the player says before its first message. A line of text, as long in
/// every version, which any Rinko can read. `word`: the one from `WHERE`.
pub fn greeting(word: &str) -> String {
    format!("rinko {VERSION:08x} {word}\n")
}

/// A number for some source (FNV-1a), behind the one for what came before.
/// Comments and white space don't count.
const fn number_of(source: &[u8], mut number: u32) -> u32 {
    let mut at: usize = 0;
    while at < source.len() {
        if source[at] == b'/' && at + 1 < source.len() && source[at + 1] == b'/' {
            while at < source.len() && source[at] != b'\n' {
                at += 1;
            }
        } else {
            if !source[at].is_ascii_whitespace() {
                number = (number ^ source[at] as u32).wrapping_mul(0x0100_0193);
            }
            at += 1;
        }
    }
    number
}

/// The environment variable that tells a program where Rinko listens and what
/// to say first: `<port>:<word>`, on this computer.
pub const WHERE: &str = "RINKO_LISTENS";

/// The environment variable that names the file with the code of all the
/// program's tests.
///
/// Needed for a test that starts its own program again, to have one test run
/// apart from the others: `current_exe()` with `--exact` and a test's name. Its
/// child has this variable, and not `WHERE`.
pub const TESTS: &str = "RINKO_TESTS";

/// From Rinko to the player.
#[derive(Clone, Debug, PartialEq)]
pub enum ToPlayer {
    /// New and changed code. Goes in between two frames, or at once in a
    /// program without frames.
    Change(Change),
    /// Calls a live function `extern "C" fn() -> i32`, which Rinko makes around
    /// `main` or a test. The number is the program's exit code. `Finished`
    /// answers.
    Run { name: String },
    /// Calls such a function on a thread of its own, once its turn comes: the
    /// tests before it have begun, and `TestsAtOnce` leaves room.
    /// `TestStarted` and `Tested` answer.
    ///
    /// Needed because each test begins with thread-locals that nobody has
    /// touched.
    Test(TestRun),
    /// How many tests run at the same time from now on. None at first. What
    /// already runs goes on.
    TestsAtOnce { count: u32 },
    /// Asks what a test has printed that still runs. `Printed` answers.
    TellPrinted { number: u32 },
    /// The tests of this program. Only in a file (`TESTS`), behind their code.
    Tests(Vec<NamedTest>),
    /// Ends the page or the program that runs now, wherever it is. The code of
    /// tests has no place where it could stop.
    Stop,
    /// Something somebody asks of the program (`rinko ask`). `Answer` answers.
    Ask(Asked),
    /// Ends the program, as its close button does, with no question to who uses
    /// it: nobody waits for the answer.
    Quit,
    /// What a file says that is no source of Rinko's, and that nobody saved yet.
    FileText(FileText),
}

/// A test to run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestRun {
    /// The answers have it too.
    pub number: u32,
    /// The live function.
    pub name: String,
    /// What its thread is called.
    pub thread: String,
    /// A live function `extern "C-unwind" fn(*const Mutex<Vec<u8>>)`: with it,
    /// all that the thread prints which calls it goes there, and what the
    /// threads print that this one starts later. It owns the pointer, which is
    /// an `Arc`'s.
    ///
    /// `None`: what the test prints goes where the program's prints go. Then it
    /// is there also when the test ends the program.
    pub keeps_prints: Option<String>,
}

/// The text an editor has for a file the program may read itself: a page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileText {
    /// The whole path, as the disk has it.
    pub path: String,
    /// `None`: what is on the disk counts again.
    pub text: Option<String>,
}

/// A `#[test]`, for a program that chooses its tests by its arguments.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedTest {
    /// As cargo writes it: `parse::tests::a_number`.
    pub name: String,
    /// The live function (`TestRun::name`).
    pub function: String,
    pub is_ignored: bool,
    /// Words that its panic has to say. `None`: it has to end without one.
    pub should_panic: Option<String>,
}

/// From the player to Rinko.
#[derive(Clone, Debug, PartialEq)]
pub enum FromPlayer {
    /// Answers `Change`. `why_not`: nothing of it is in place, the program
    /// runs on as before.
    Applied { change: u64, why_not: Option<String> },
    /// Answers `Change` in place of `Applied`: a value the program holds could
    /// not become what the new code takes it for. The program has to be started
    /// again.
    ValuesLost { change: u64, why: String },
    /// Live code panicked. The program runs on.
    Panicked(Panic),
    /// Answers `Run`. A program without frames ends with the last `code` when
    /// it is asked to quit or Rinko has ended.
    Finished { name: String, code: i32, panicked: bool },
    /// Answers `Ask`, maybe some frames later. `is_done`: what was asked for is
    /// done. Else `text` says why not.
    Answer { number: u32, text: String, is_done: bool },
    /// Comes right before the test begins.
    TestStarted { number: u32 },
    /// Answers `Test`. `panic`: what ended it, where one did. `printed`: what
    /// `TestRun::keeps_prints` kept. `micros`: how long it ran.
    ///
    /// All else the program printed is out by then, with `end_of_output` behind
    /// it.
    Tested { number: u32, code: i32, panic: Option<Panic>, printed: String, micros: u64 },
    /// Answers `TellPrinted`: what is kept so far. Empty also for a test that
    /// is over.
    Printed { number: u32, printed: String },
    /// All of `Change::once` whose newest code comes too late. Told when that
    /// changes.
    TooLate(Vec<Target>),
}

/// What the player prints when the test with this number is over.
///
/// Needed because what a program prints takes another way than `Tested`: without
/// it nobody knows whether more is to come.
pub fn end_of_output(number: u32) -> String {
    format!("\u{1}the end of {number}\u{1}")
}

/// What somebody asks of the program: `press playAgain`. Rinko does not know
/// the words, the library that runs the program does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub number: u32,
    pub words: Vec<String>,
    /// The folder of who asks: a file the words name is from there.
    pub folder: String,
}

/// Pieces that belong together: all of them go in, or none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub number: u64,
    pub functions: Vec<Function>,
    /// A constant comes after the ones it needs for its own value.
    pub data: Vec<Data>,
    /// Live functions `extern "C" fn() -> i32` to call once, in this order,
    /// when all of it is in place and before the program goes on. They make
    /// new values of the old ones where an edit changed a type.
    pub convert: Vec<String>,
    /// Values of a changed type that nobody can convert when another thread than
    /// the one that converts is in the function which has them. Then the change
    /// does not go in.
    pub held: Vec<HeldValue>,
    /// Code that this change is about and that runs once. A `Function` of a
    /// thread: it is too late while the thread is in the code from before. A
    /// static as `Data`, whose first use makes its value: it is too late when that
    /// has been. The player says so (`FromPlayer::TooLate`).
    pub once: Vec<Target>,
    /// Statics that stay as they are where the program has them, whatever their first
    /// value is now. Only code that ran before `main` reads them.
    pub kept: Vec<Name>,
    /// A live function `extern "C" fn(*mut &'static dyn GlobalAlloc)`, which
    /// writes what the program takes its memory from after this change. Has to
    /// come in the first change, and that one has to be small (`Allocator`).
    pub allocator: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeldValue {
    pub function: Name,
    /// For `FromPlayer::ValuesLost`.
    pub why: Name,
}

/// One function's machine code.
#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    /// The same for the same function in every change. Callers reach it by a
    /// jump at a fixed address, so a new version takes effect at the next
    /// call.
    pub name: Name,
    pub code: Part,
    pub links: Vec<Link>,
    /// The C libraries it calls, each as a whole path or as a name that the
    /// system looks for. The player loads those the program does not have yet.
    pub libraries: Vec<Name>,
    pub unwind: Unwind,
    pub at_panic: AtPanic,
    /// The source file, for a panic's trace. Empty: none.
    pub file: Name,
    /// Which source line each part of the code comes from. Sorted.
    pub lines: Vec<LineAt>,
    /// The functions whose code was copied into this one, for the trace.
    pub copied: Vec<Copied>,
}

/// From this byte of the code on, the source line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineAt {
    pub from: u32,
    pub within: Within,
    pub line: u32,
}

/// Which function a part of the code was written in: 0 for the one that has
/// it, `n` for the one that `Function::copied` has at `n - 1`.
pub type Within = u32;

/// A function that was copied into the one that calls it. A trace names both.
#[derive(Clone, Debug, PartialEq)]
pub struct Copied {
    pub name: Name,
    pub file: Name,
    /// The line of the call, and the function that has it: one copied before.
    pub called_at: (u32, Within),
}

/// How the operating system gets out of a function when a panic passes it.
#[derive(Clone, Debug, PartialEq)]
pub enum Unwind {
    None,
    /// Windows on x64: an `UNWIND_INFO`.
    Windows(Vec<u8>),
    /// Linux and Mac: an `.eh_frame` with one entry. The 8 bytes at
    /// `function_at` get the function's address.
    ///
    /// `cleanup_at`, for a function with something in `at_panic`: the place
    /// for the address of the player's handler, and the one for its list's.
    EhFrame { bytes: Vec<u8>, function_at: u32, cleanup_at: Option<(u32, u32)> },
}

/// What a function holds that has to be dropped when a panic passes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AtPanic {
    /// Calls that a panic can come out of, by the place in the code they
    /// return to, and which of `drops` is the first one there.
    ///
    /// WARNING: Windows takes `add rsp, …; ret` behind a call for the
    /// function's end, where nothing is left to drop. Another instruction has
    /// to stand between.
    pub calls: Vec<(u32, u32)>,
    pub drops: Vec<DropAtPanic>,
}

/// One value to drop.
///
/// Its places count from the stack pointer at the call. On Windows, where the
/// unwind data names a frame register: from the place that one gives.
#[derive(Clone, Debug, PartialEq)]
pub struct DropAtPanic {
    /// Where the value is.
    pub at: i32,
    /// `at` has an address, and the value is so many bytes behind that.
    pub behind: Option<u32>,
    /// Where a second word for the function is: a slice's length.
    pub extra_at: Option<i32>,
    /// Where a byte is that is 0 when there is no value now.
    pub flag_at: Option<i32>,
    /// A live function `extern "C" fn(*mut u8, usize)`, or without the second.
    pub function: Name,
    /// The one after it: an earlier one in the list.
    pub then: Option<u32>,
}

/// Bytes the code reads or writes: a constant, a static, a table of functions.
#[derive(Clone, Debug, PartialEq)]
pub struct Data {
    pub name: Name,
    pub kind: DataKind,
    /// Zeros where `init` fills them.
    pub bytes: Part,
    pub align: u32,
    pub links: Vec<Link>,
    /// A live function `extern "C" fn(*mut u8)` that writes the value into the
    /// bytes. Runs once, before any new code does.
    pub init: Option<Name>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataKind {
    /// Never written after `init`. A new version is a new piece of memory:
    /// old code may still read the old one.
    Constant,
    /// Keeps its value from change to change. A changed `init` or size gives
    /// it a new one.
    Static,
    /// What `rinko_thread_local` takes: three words, the size, the alignment
    /// and the function that fills a new thread's copy.
    ThreadLocal,
    /// A `dyn` value's table. Written over in place, so values made before the
    /// change use the new functions.
    Table,
}

/// A place in code or data that needs an address.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub at: u32,
    pub kind: LinkKind,
    pub to: Target,
    pub add: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkKind {
    /// 8 bytes: the address.
    Absolute64,
    /// 4 bytes: the address, counted from the link's own place. `add` has the
    /// -4 an x64 instruction needs.
    Relative32,
    /// Arm: a `bl` or `b`, up to 128 MB away.
    ArmCall26,
    /// Arm: an `adrp`, to the address's page.
    ArmPage21,
    /// Arm: the low 12 bits, in an `add`.
    ArmLow12,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Target {
    /// A live function, by its fixed address.
    Function(Name),
    Data(Name),
    /// A function or a static rustc compiled into the player, by its symbol.
    Compiled(Name),
    /// A function of the operating system or C's library, or one of the
    /// player's own (`helpers`). One that is not there panics when it is
    /// called (`missing`).
    Foreign(Name),
    /// A static of theirs. One that is not there refuses the change: nobody
    /// would notice that its value is wrong.
    ForeignStatic(Name),
}

/// What a panic in live code said.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Panic {
    pub message: String,
    pub file: String,
    pub line: u32,
    /// Live functions that were running, innermost first: name, file, line.
    pub calls: Vec<(String, String, u32)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_another_when_code_is_and_not_for_a_comment() {
        let number = |source: &str| number_of(source.as_bytes(), 1);
        let code: u32 = number("struct A { a: u8 }");
        assert_eq!(number("/// Says what.\r\nstruct A {\r\n    a: u8 // one\r\n}\r\n"), code);
        assert_ne!(number("struct A { a: u16 }"), code);
        assert_ne!(number_of(b"struct A { a: u8 }", 2), code);
    }
}
