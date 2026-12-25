//! A program with live code that Rinko did not start: the code is in a file.
//!
//! Needed for a test that starts a program of its own project, and for any that
//! starts itself again: nobody is there to send it the code.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::{env, io, mem, process, thread};

use crate::chosen;
use crate::connection::{self, PANICKED_CODE};
use crate::encode::{read_frame, write_frame};
use crate::loader::Program;
use crate::message::{Change, TESTS, ToPlayer, greeting};
use crate::panics;

/// The file with the code of the program at this path.
pub fn code_file(program: &Path) -> PathBuf {
    let mut name: OsString = program.as_os_str().to_owned();
    name.push(".code");
    name.into()
}

/// Writes the code for the program at this path. `main`: the live function to
/// run (`ToPlayer::Run`).
pub fn write_code(program: &Path, changes: Vec<Change>, main: String) -> io::Result<()> {
    write_file(&code_file(program), changes, ToPlayer::Run { name: main })
}

/// Writes a file with code. `then`: `ToPlayer::Run`, or `Tests` for the file of
/// `message::TESTS`.
pub fn write_file(file: &Path, changes: Vec<Change>, then: ToPlayer) -> io::Result<()> {
    let mut bytes: Vec<u8> = greeting("").into_bytes();
    for message in changes.into_iter().map(ToPlayer::Change).chain([then]) {
        write_frame(&mut bytes, &message)?;
    }
    // In one step: one that starts now reads all of the old file, or of this one.
    let coming: PathBuf = file.with_extension(format!("{}-{:?}", process::id(), thread::current().id()));
    fs::write(&coming, &bytes)?;
    fs::rename(&coming, file).inspect_err(|_| _ = fs::remove_file(&coming))
}

/// All that the `main` of a program does which has nothing but live code: runs
/// the code in its file, or what Rinko asks for. Returns the exit code.
pub fn run_program() -> i32 {
    if let Some(player) = connection::connect() {
        return player.serve();
    }
    run_alone().unwrap_or_else(|| {
        eprintln!("Rinko starts this program");
        1
    })
}

/// Runs the code that lies in a file for this program, and returns the exit
/// code: a live program has started it, or a test. Ask for a player first
/// (`connect`).
///
/// `None`: there is no such file.
pub fn run_alone() -> Option<i32> {
    let beside: Option<PathBuf> = env::current_exe().ok().map(|program| code_file(&program)).filter(|file| file.exists());
    let file: PathBuf = beside.or_else(|| env::var_os(TESTS).map(PathBuf::from))?;
    let ran: Result<i32, String> = File::open(&file).map_err(|why| format!("{}: {why}", file.display())).and_then(|file| run(BufReader::new(file)));
    Some(ran.unwrap_or_else(|why| {
        eprintln!("{why}");
        1
    }))
}

/// Puts all code in, and returns what stands behind it. Each change goes in
/// before the next one is read: the first can bring the allocator that the rest
/// is read with.
fn put_in(program: &mut Program, mut from: impl Read) -> Result<ToPlayer, String> {
    let no_code = || "the file holds no code for this program".to_string();
    let mut said: Vec<u8> = vec![0; greeting("").len()];
    from.read_exact(&mut said).map_err(|_| no_code())?;
    if said != greeting("").as_bytes() {
        return Err(no_code());
    }
    loop {
        match read_frame(&mut from).map_err(|_| no_code())?.ok_or_else(no_code)? {
            ToPlayer::Change(change) => program.apply(change)?,
            then => return Ok(then),
        }
    }
}

fn run(code: impl Read) -> Result<i32, String> {
    let mut program: Program = Program::new()?;
    // Nobody listens. Without it live code that sets a hook of its own would
    // have none.
    panics::watch(|_| {});
    let main: String = match put_in(&mut program, code)? {
        ToPlayer::Run { name } => name,
        ToPlayer::Tests(tests) => return chosen::run(&program, &tests, env::args().skip(1).collect()),
        _ => return Err("the file does not say what to run".into()),
    };
    let address: usize = program.function(&main).ok_or_else(|| format!("there is no live function `{main}`"))?;
    // SAFETY: Rinko names only functions of this shape here.
    let function: extern "C-unwind" fn() -> i32 = unsafe { mem::transmute(address) };
    // Rust 1.100 takes only a closure here.
    #[allow(clippy::redundant_closure)]
    Ok(panic::catch_unwind(AssertUnwindSafe(|| function())).unwrap_or_else(|payload| {
        // Dropping it could panic again.
        mem::forget(payload);
        PANICKED_CODE
    }))
}
