//! A live program that starts itself again: `storvald.exe keeper`, with
//! `std::env::current_exe`. What it starts runs the same code, alone.
//!
//! Needed because the program's file has no code of the project in it. So when
//! live code asks for that file, the code as it is now goes beside it
//! (`alone`), where every program started from it finds it.
//!
//! Gotcha: compiled code that asks for the file writes none. A program that
//! starts itself through a crate Rinko does not make starts with the code of
//! the last time live code asked, or with none.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::{env, io};

use crate::connection::Player;
use crate::{alone, connection};

/// Which change the file holds. 0: this program has written none.
static WRITTEN: Mutex<u64> = Mutex::new(0);

/// Takes the place of `std::env::current_exe` in live code
/// (`helpers::REPLACED`).
pub fn rinko_current_exe() -> io::Result<PathBuf> {
    let program: PathBuf = env::current_exe()?;
    if let Some(player) = connection::connect()
        && let Err(why) = write_code(&player, &program)
    {
        eprintln!("{}: the program can't start itself with its code as it is now: {why}", program.display());
    }
    Ok(program)
}

fn write_code(player: &Player, program: &Path) -> io::Result<()> {
    // Nothing runs that would need it: a test has its own way (`message::TESTS`).
    let Some(main) = player.main() else { return Ok(()) };
    let mut written = WRITTEN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((number, code)) = player.code_after(*written) {
        alone::write_code(program, vec![code], main)?;
        *written = number;
    }
    Ok(())
}
