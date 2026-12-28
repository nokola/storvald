//! Reads the stack of each thread that waits in the system, from the files that
//! Linux has of them.
//!
//! No thread is stopped for it: that takes a signal, and a signal ends some waits
//! of the program early.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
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
    /// Or Linux doesn't say.
    Runs,
    Ended,
}

/// Only asked for where code is freed.
pub fn own_stack(_look: &mut dyn FnMut(&[usize])) -> bool {
    false
}

/// Shows `look` the stack of every other thread that waits, in pieces. Returns
/// whether that was all of them: none runs without a break, and each stack could be
/// read.
pub fn other_stacks(look: &mut dyn FnMut(&[usize])) -> bool {
    // SAFETY: takes nothing, and only returns a number.
    let own: String = unsafe { libc::gettid() }.to_string();
    let Ok(threads) = fs::read_dir(THREADS) else { return false };
    let others = threads.filter_map(|thread| thread.ok()?.file_name().into_string().ok()).filter(|thread| *thread != own);
    let mut stacks: Vec<usize> = Vec::new();
    let mut has_seen_all: bool = true;
    for thread in others {
        match once_it_waits(&thread) {
            Found::Waits { stack } => stacks.push(stack),
            Found::Runs => has_seen_all = false,
            Found::Ended => {}
        }
    }
    // Read as a file, because the memory is gone when the thread has ended
    // meanwhile.
    let (Ok(pieces), Ok(memory)) = (pieces_of_memory(), File::open("/proc/self/mem")) else { return false };
    for stack in stacks {
        has_seen_all &= pieces.range(..=stack).next_back().is_some_and(|(_, end)| show(&memory, stack, *end, look) > 0);
    }
    has_seen_all
}

fn once_it_waits(thread: &str) -> Found {
    for _ in 0..TRIES {
        match fs::read_to_string(format!("{THREADS}/{thread}/syscall")) {
            Ok(text) => {
                if let Some(stack) = stack_in(&text) {
                    return Found::Waits { stack };
                }
            }
            Err(why) if why.kind() == ErrorKind::NotFound || why.raw_os_error() == Some(libc::ESRCH) => return Found::Ended,
            Err(_) => {}
        }
        thread::sleep(BETWEEN_TRIES);
    }
    Found::Runs
}

/// What the file says: `running`, or numbers, of which the last but one is where
/// the stack is.
fn stack_in(text: &str) -> Option<usize> {
    let number: &str = text.split_whitespace().rev().nth(1)?;
    usize::from_str_radix(number.trim_start_matches("0x"), 16).ok()
}

/// Where each piece of the program's memory starts and ends.
fn pieces_of_memory() -> io::Result<BTreeMap<usize, usize>> {
    let text: String = fs::read_to_string("/proc/self/maps")?;
    let number = |digits: &str| usize::from_str_radix(digits, 16).ok();
    Ok(text.lines().filter_map(|line| line.split_whitespace().next()?.split_once('-')).filter_map(|(start, end)| Some((number(start)?, number(end)?))).collect())
}

/// Shows `look` what is in the memory from `start` on, up to the first page that
/// nobody can read, or to `end`. Returns how many bytes that was.
///
/// Needed because a thread's stack can end before `end`: since glibc 2.42 the
/// stacks of several threads are one piece of memory, with a page between them that
/// nobody can read.
fn show(memory: &File, start: usize, end: usize, look: &mut dyn FnMut(&[usize])) -> usize {
    const WORD: usize = size_of::<usize>();
    let mut bytes: Vec<u8> = vec![0; 1 << 16];
    let first: usize = start.next_multiple_of(WORD);
    let mut at: usize = first;
    while at < end {
        let most: usize = (end - at).min(bytes.len());
        // Fewer than asked for where such a page comes, and an error right at it.
        let Ok(count @ 1..) = memory.read_at(&mut bytes[..most], at as u64) else { break };
        let words: Vec<usize> = bytes[..count].as_chunks::<WORD>().0.iter().map(|word| usize::from_ne_bytes(*word)).collect();
        look(&words);
        at += count;
    }
    at - first
}

#[cfg(test)]
mod tests {
    use std::hint::black_box;
    use std::ops::Range;
    use std::sync::{Arc, Barrier, mpsc};

    use super::*;
    use crate::threads::find_in;

    #[test]
    fn a_thread_that_waits_says_where_its_stack_is() {
        assert_eq!(stack_in("202 0x7f1 0x189 0x0 0x0 0x0 0xffffffff 0x7ffd5ef0 0x7f4c1a2b\n"), Some(0x7ffd5ef0));
        assert_eq!(stack_in("-1 0x7ffd5ef0 0x7f4c1a2b\n"), Some(0x7ffd5ef0));
        assert_eq!(stack_in("running\n"), None);
    }

    /// Several, because the stack of each lies right below that of the one before.
    /// Red when the first page that nobody can read keeps what is before it from
    /// being seen.
    #[test]
    fn every_thread_that_waits_is_found_by_what_is_on_its_stack() {
        const COUNT: usize = 4;
        const MARK: usize = 0x5eed_0000_0000;
        let marks: Vec<Range<usize>> = (0..COUNT).map(|at| MARK + at..MARK + at + 1).collect();
        let (barrier, (tell, told)) = (Arc::new(Barrier::new(COUNT + 1)), mpsc::channel());
        let waiting: Vec<_> = (0..COUNT)
            .map(|at| {
                let (barrier, tell) = (barrier.clone(), tell.clone());
                thread::spawn(move || {
                    let mark: usize = MARK + at;
                    // Without it the value can be in a register only.
                    black_box(&mark);
                    // SAFETY: takes nothing, and only returns a number.
                    tell.send((at, unsafe { libc::gettid() })).unwrap();
                    barrier.wait();
                    black_box(&mark);
                })
            })
            .collect();
        let mut threads: Vec<(usize, i32)> = told.iter().take(COUNT).collect();
        threads.sort_unstable();
        // Each thread says its number before it waits. On a busy machine one
        // can be kept off the CPU for longer than `find_in` looks for it, and is
        // then passed over as a thread that runs: two of four were, in one run
        // on GitHub. So wait until all four wait, three looks in a row.
        let all_wait = || threads.iter().all(|(_, thread)| fs::read_to_string(format!("{THREADS}/{thread}/syscall")).is_ok_and(|said| stack_in(&said).is_some()));
        let (began, mut looks_in_a_row): (std::time::Instant, u32) = (std::time::Instant::now(), 0);
        while looks_in_a_row < 3 && began.elapsed() < Duration::from_secs(10) {
            looks_in_a_row = if all_wait() { looks_in_a_row + 1 } else { 0 };
            thread::sleep(BETWEEN_TRIES);
        }
        let mut are_found: Vec<bool> = vec![false; COUNT];
        find_in(&marks, &mut are_found);
        let reports: Vec<String> = threads.iter().map(|(_, thread)| report_of(*thread, &marks)).collect();
        barrier.wait();
        waiting.into_iter().for_each(|thread| thread.join().unwrap());
        assert_eq!(are_found, vec![true; COUNT], "\n{}", reports.join("\n"));
    }

    /// What there is to know of a thread, for a person who has no Linux at hand.
    fn report_of(thread: i32, marks: &[Range<usize>]) -> String {
        let said = fs::read_to_string(format!("{THREADS}/{thread}/syscall"));
        let Some(stack) = said.as_deref().ok().and_then(stack_in) else { return format!("{thread}: syscall says {said:?}") };
        let Ok((pieces, memory)) = pieces_of_memory().and_then(|pieces| Ok((pieces, File::open("/proc/self/mem")?))) else { return format!("{thread}: no maps or mem") };
        let piece = pieces.range(..=stack).next_back();
        let mut seen: Vec<usize> = Vec::new();
        let count: usize = piece.map_or(0, |(_, end)| show(&memory, stack, *end, &mut |words| seen.extend(words.iter().filter(|word| marks.iter().any(|mark| mark.contains(word))))));
        format!("{thread}: syscall says {said:?}, its stack is at {stack:#x} in {piece:x?}, {count} bytes of it were read, and of {marks:x?} it has {seen:x?}")
    }
}
