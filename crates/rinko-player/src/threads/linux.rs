//! Reads the stack of each thread that waits in the system, from the files that
//! Linux has of them.
//!
//! No thread is stopped for it: that takes a signal, and a signal ends some waits
//! of the program early.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::os::unix::fs::FileExt as _;
use std::thread;
use std::time::Duration;

/// Where the threads of this program are listed, each a folder by its number.
const THREADS: &str = "/proc/self/task";

/// How often a thread is looked for that does not wait, and how long after each
/// time.
const TRIES: usize = 10;
const BETWEEN_TRIES: Duration = Duration::from_millis(2);

enum Found {
    /// Its stack goes on from here to the end of that memory.
    Waits { stack: usize },
    Runs,
    /// It ended, or Linux does not say.
    Nothing,
}

/// Only asked for where code is freed.
pub fn own_stack(_look: &mut dyn FnMut(&[usize])) -> bool {
    false
}

/// Shows `look` the stack of every other thread that waits, in pieces. Returns
/// whether none of them runs without a break.
pub fn other_stacks(look: &mut dyn FnMut(&[usize])) -> bool {
    // SAFETY: takes nothing, and only returns a number.
    let own: String = unsafe { libc::gettid() }.to_string();
    let Ok(threads) = fs::read_dir(THREADS) else { return true };
    let others = threads.filter_map(|thread| thread.ok()?.file_name().into_string().ok()).filter(|thread| *thread != own);
    let mut stacks: Vec<usize> = Vec::new();
    let mut do_all_wait: bool = true;
    for thread in others {
        match once_it_waits(&thread) {
            Found::Waits { stack } => stacks.push(stack),
            Found::Runs => do_all_wait = false,
            Found::Nothing => {}
        }
    }
    // Read as a file, because the memory is gone when the thread has ended
    // meanwhile.
    if let (Ok(pieces), Ok(memory)) = (pieces_of_memory(), File::open("/proc/self/mem")) {
        for stack in stacks {
            if let Some((_, end)) = pieces.range(..=stack).next_back() {
                _ = show(&memory, stack, *end, look);
            }
        }
    }
    do_all_wait
}

fn once_it_waits(thread: &str) -> Found {
    for _ in 0..TRIES {
        match found_in(&fs::read_to_string(format!("{THREADS}/{thread}/syscall")).unwrap_or_default()) {
            Found::Runs => thread::sleep(BETWEEN_TRIES),
            found => return found,
        }
    }
    Found::Runs
}

/// What the file says: `running`, or numbers, of which the last but one is where
/// the stack is.
fn found_in(text: &str) -> Found {
    if text.trim() == "running" {
        return Found::Runs;
    }
    let stack = text.split_whitespace().rev().nth(1).and_then(|number| usize::from_str_radix(number.trim_start_matches("0x"), 16).ok());
    stack.map_or(Found::Nothing, |stack| Found::Waits { stack })
}

/// Where each piece of the program's memory starts and ends.
fn pieces_of_memory() -> io::Result<BTreeMap<usize, usize>> {
    let text: String = fs::read_to_string("/proc/self/maps")?;
    let number = |digits: &str| usize::from_str_radix(digits, 16).ok();
    Ok(text.lines().filter_map(|line| line.split_whitespace().next()?.split_once('-')).filter_map(|(start, end)| Some((number(start)?, number(end)?))).collect())
}

fn show(memory: &File, start: usize, end: usize, look: &mut dyn FnMut(&[usize])) -> io::Result<()> {
    const WORD: usize = size_of::<usize>();
    let mut bytes: Vec<u8> = vec![0; 1 << 16];
    let mut at: usize = start.next_multiple_of(WORD);
    while at < end {
        let part: &mut [u8] = &mut bytes[..(end - at).min(1 << 16)];
        memory.read_exact_at(part, at as u64)?;
        let words: Vec<usize> = part.as_chunks::<WORD>().0.iter().map(|word| usize::from_ne_bytes(*word)).collect();
        look(&words);
        at += part.len();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_that_waits_says_where_its_stack_is() {
        assert!(matches!(found_in("202 0x7f1 0x189 0x0 0x0 0x0 0xffffffff 0x7ffd5ef0 0x7f4c1a2b\n"), Found::Waits { stack: 0x7ffd5ef0 }));
        assert!(matches!(found_in("-1 0x7ffd5ef0 0x7f4c1a2b\n"), Found::Waits { stack: 0x7ffd5ef0 }));
        assert!(matches!((found_in("running\n"), found_in("")), (Found::Runs, Found::Nothing)));
    }
}
