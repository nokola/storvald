//! What Rinko and the player say to each other.
//!
//! Rinko, in its own process, makes machine code and sends it. The player, in
//! the running program, puts it in place and answers. Both are of one version
//! (`VERSION`), so nothing here has to stay readable by an older one.

/// Both sides check it before the first message.
pub const VERSION: u32 = 1;

/// The environment variable that tells a program where Rinko listens and what
/// to say first: `<port>:<word>`, on this computer.
pub const WHERE: &str = "RINKO_LISTENS";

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
    /// Ends the page or the test that runs now, wherever it is.
    Stop,
    /// Ends the program, as its close button does.
    Quit,
}

/// From the player to Rinko.
#[derive(Clone, Debug, PartialEq)]
pub enum FromPlayer {
    Hello { version: u32, word: String, process: u32 },
    /// Answers `Change`. `why_not`: nothing of it is in place, the program
    /// runs on as before.
    Applied { change: u64, why_not: Option<String> },
    /// Live code panicked. The program runs on.
    Panicked(Panic),
    /// Answers `Run`. A program without frames ends with the last `code` when
    /// it is asked to quit or Rinko has ended.
    Finished { name: String, code: i32, panicked: bool },
}

/// Pieces that belong together: all of them go in, or none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub number: u64,
    pub functions: Vec<Function>,
    /// A constant comes after the ones it needs for its own value.
    pub data: Vec<Data>,
}

/// One function's machine code.
#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    /// The same for the same function in every change. Callers reach it by a
    /// jump at a fixed address, so a new version takes effect at the next
    /// call.
    pub name: String,
    pub code: Vec<u8>,
    pub links: Vec<Link>,
    pub unwind: Unwind,
    /// The source file, for a panic's trace. Empty: none.
    pub file: String,
    /// From this place in the code on, the source line. Sorted.
    pub lines: Vec<(u32, u32)>,
}

/// How the operating system gets out of a function when a panic passes it.
#[derive(Clone, Debug, PartialEq)]
pub enum Unwind {
    None,
    /// Windows on x64: an `UNWIND_INFO`.
    Windows(Vec<u8>),
    /// Linux and Mac: an `.eh_frame` with one entry. The 8 bytes at
    /// `function_at` get the function's address.
    EhFrame { bytes: Vec<u8>, function_at: u32 },
}

/// Bytes the code reads or writes: a constant, a static, a table of functions.
#[derive(Clone, Debug, PartialEq)]
pub struct Data {
    pub name: String,
    pub kind: DataKind,
    /// Zeros where `init` fills them.
    pub bytes: Vec<u8>,
    pub align: u32,
    pub links: Vec<Link>,
    /// A live function `extern "C" fn(*mut u8)` that writes the value into the
    /// bytes. Runs once, before any new code does.
    pub init: Option<String>,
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
#[derive(Clone, Debug, PartialEq)]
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

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Target {
    /// A live function, by its fixed address.
    Function(String),
    Data(String),
    /// A function or a static rustc compiled into the player, by its symbol.
    Compiled(String),
    /// A function of the operating system or C's library, or one of the
    /// player's own (`helpers`).
    Foreign(String),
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
