//! Finds words in the files of a project, for the box over its tree
//! (`project_page/find_all.rs`).
//!
//! No page here: files and words go in, lines come out. No index either: an
//! index must be kept true at each save, and a plain look through 2,300 files
//! with 47 MB is done before the next letter is typed.

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::{Duration, Instant};

use memchr::{memchr, memchr_iter, memchr2_iter, memmem, memrchr};
use turbodot::Waker;
use turbodot::gogo::find_any_case;

use crate::file_page::MAX_TEXT_BYTES;
use crate::text_file::TextFile;

/// How many lines a search brings at most.
///
/// Needed because "the" is in 112,000 lines of a project of this size: nobody
/// reads them, and the rows would take longer to make than the look takes.
pub const LINES_AT_MOST: usize = 2_000;

/// How often a search that runs hands over what it has so far.
const SHOWS_EACH: Duration = Duration::from_millis(100);

/// How many threads look at most. More wait for the disk, and for each other.
const THREADS_AT_MOST: usize = 8;

/// How many letters of a line stand before the words at most.
///
/// Needed because the tree's pane is narrow: after a long start of a line the
/// words would be out of view.
const LETTERS_BEFORE: usize = 24;

/// How many letters after the words are kept: more than the widest pane shows.
/// A picture in an `.svg` can be one line of 400,000.
const LETTERS_AFTER: usize = 200;

/// The words to look for.
///
/// Big and small letters are one, until a big one is typed: `Boss` is then
/// found with that B alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    text: String,
    is_as_typed: bool,
}

impl Words {
    /// What a person typed. `None`: nothing to look for.
    pub fn of(typed: &str) -> Option<Words> {
        let is_as_typed: bool = typed.chars().any(char::is_uppercase);
        (!typed.trim().is_empty()).then(|| Words { text: typed.to_string(), is_as_typed })
    }
}

/// How words are looked for, made once for all files.
enum Finder<'w> {
    AsTyped(Box<memmem::Finder<'w>>),
    /// Words of A to Z, digits and signs, big and small letters taken as one.
    AnyCaseAscii { first: [u8; 2], words: &'w [u8] },
    /// Words with other letters (É, Ж): each letter of a text is compared.
    AnyCase(&'w str),
}

impl<'w> Finder<'w> {
    fn of(words: &'w Words) -> Finder<'w> {
        let text: &str = &words.text;
        if words.is_as_typed {
            Finder::AsTyped(Box::new(memmem::Finder::new(text)))
        } else if text.is_ascii() {
            let first: u8 = text.as_bytes()[0];
            Finder::AnyCaseAscii { first: [first.to_ascii_lowercase(), first.to_ascii_uppercase()], words: text.as_bytes() }
        } else {
            Finder::AnyCase(text)
        }
    }

    /// The first place of the words in `text` from `from` on.
    fn find(&self, text: &str, from: usize) -> Option<Range<usize>> {
        match self {
            Finder::AsTyped(finder) => finder.find(&text.as_bytes()[from..]).map(|at| from + at..from + at + finder.needle().len()),
            Finder::AnyCaseAscii { first: [small, big], words } => {
                let rest: &[u8] = &text.as_bytes()[from..];
                let at: usize = memchr2_iter(*small, *big, rest).find(|at| rest.get(*at..at + words.len()).is_some_and(|here| here.eq_ignore_ascii_case(words)))?;
                Some(from + at..from + at + words.len())
            }
            Finder::AnyCase(words) => find_any_case(text, words, from),
        }
    }
}

/// A line with the words in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundLine {
    /// Which line of its file, from 1.
    pub number: u32,
    /// Where the words are in the whole line, in bytes: the first of them.
    pub at: Range<usize>,
    /// The line as a row shows it: what is before the words, the words, and
    /// what is after them, cut where it is long.
    pub before: String,
    pub words: String,
    pub after: String,
}

impl FoundLine {
    fn of(line: &str, at: Range<usize>, number: u32) -> FoundLine {
        let before: &str = line[..at.start].trim_start();
        let before: String = match before.char_indices().rev().nth(LETTERS_BEFORE - 1).filter(|(from, _)| *from > 0) {
            Some((from, _)) => format!("…{}", &before[from..]),
            None => before.to_string(),
        };
        let after: String = line[at.end..].trim_end().chars().take(LETTERS_AFTER).collect();
        FoundLine { number, words: line[at.clone()].to_string(), before, after, at }
    }
}

/// A file with the words in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundFile {
    /// Its path from the project's folder.
    pub path: String,
    /// The lines that have them, in order.
    pub lines: Vec<FoundLine>,
}

/// What a search found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// The files, in the order of `FilesToSearch`.
    pub files: Vec<FoundFile>,
    /// There are more lines than `LINES_AT_MOST`.
    pub is_cut: bool,
    /// The search looked through all it was to look through.
    pub is_done: bool,
}

impl Found {
    pub fn line_count(&self) -> usize {
        self.files.iter().map(|file| file.lines.len()).sum()
    }

    /// The files of `found`, each with its place among those looked through.
    ///
    /// Keeps the first `LINES_AT_MOST` lines. Gotcha: these are the first of all
    /// of them, and not those a fast thread happened to bring: the threads take
    /// the files in their order, so all files before the last one taken were
    /// looked at.
    fn of(mut found: Vec<(usize, FoundFile)>, is_done: bool) -> Found {
        found.sort_by_key(|(place, _)| *place);
        let mut room: usize = LINES_AT_MOST;
        let mut is_cut: bool = false;
        let mut files: Vec<FoundFile> = Vec::with_capacity(found.len());
        for (_, mut file) in found {
            is_cut |= file.lines.len() > room;
            file.lines.truncate(room);
            room -= file.lines.len();
            if !file.lines.is_empty() {
                files.push(file);
            }
        }
        Found { files, is_cut, is_done }
    }
}

/// The lines of `text` that `finder` finds its words in, no more than
/// `at_most`.
fn lines_with(text: &str, finder: &Finder<'_>, at_most: usize) -> Vec<FoundLine> {
    let bytes: &[u8] = text.as_bytes();
    let mut lines: Vec<FoundLine> = Vec::new();
    // `number` is that of the line `counted_to` is in.
    let (mut number, mut counted_to, mut from): (u32, usize, usize) = (1, 0, 0);
    while lines.len() < at_most
        && let Some(at) = finder.find(text, from)
    {
        number += memchr_iter(b'\n', &bytes[counted_to..at.start]).count() as u32;
        counted_to = at.start;
        let start: usize = memrchr(b'\n', &bytes[..at.start]).map_or(0, |end| end + 1);
        let end: usize = memchr(b'\n', &bytes[at.end..]).map_or(bytes.len(), |end| at.end + end);
        lines.push(FoundLine::of(&text[start..end], at.start - start..at.end - start, number));
        from = end;
    }
    lines
}

/// The files a search looks through.
#[derive(Clone, Debug, Default)]
pub struct FilesToSearch {
    pub folder: PathBuf,
    /// Their paths from `folder`, in the order the results have. Shared: each
    /// letter typed starts another search through the same files.
    pub paths: Arc<Vec<String>>,
    /// The text of those that were typed in and are not saved, by their paths:
    /// it is looked through in the place of what the disk has.
    pub typed: HashMap<String, String>,
}

impl FilesToSearch {
    /// The text of the file at `path`. `None`: no text, or too much of it for
    /// a page to show.
    fn text_of(&self, path: &str) -> Option<String> {
        let place: PathBuf = self.folder.join(path);
        if std::fs::metadata(&place).ok()?.len() > MAX_TEXT_BYTES {
            return None;
        }
        TextFile::of(std::fs::read(place).ok()?).map(|file| file.text)
    }

    /// Looks through the files that no other thread took yet, in their order,
    /// until `LINES_AT_MOST` lines are found or nobody wants them any more.
    fn look(&self, finder: &Finder<'_>, shared: &Shared, found: &Sender<(usize, FoundFile)>) {
        while shared.is_wanted.load(Ordering::Relaxed) && shared.line_count.load(Ordering::Relaxed) <= LINES_AT_MOST {
            let place: usize = shared.next.fetch_add(1, Ordering::Relaxed);
            let Some(path) = self.paths.get(place) else { return };
            // One more than is kept says that there are more.
            let lines: Vec<FoundLine> = match self.typed.get(path) {
                Some(text) => lines_with(text, finder, LINES_AT_MOST + 1),
                None => self.text_of(path).map(|text| lines_with(&text, finder, LINES_AT_MOST + 1)).unwrap_or_default(),
            };
            if !lines.is_empty() {
                shared.line_count.fetch_add(lines.len(), Ordering::Relaxed);
                // An error: the search ended.
                let _ = found.send((place, FoundFile { path: path.clone(), lines }));
            }
        }
    }
}

/// What the threads of a search share.
struct Shared {
    /// The place of the next file to look at.
    next: AtomicUsize,
    /// How many lines all of them found.
    line_count: AtomicUsize,
    /// False once the `Search` is dropped.
    is_wanted: Arc<AtomicBool>,
}

/// A search that runs on threads of its own. One that is dropped ends at the
/// next file.
pub struct Search {
    of_thread: Receiver<Found>,
    is_wanted: Arc<AtomicBool>,
}

impl Search {
    /// Looks for `words` in `files`, and wakes the window with `waker` each
    /// time there is something to `take`.
    pub fn start(files: FilesToSearch, words: Words, waker: Waker) -> Search {
        let (to_page, of_thread) = mpsc::channel();
        let is_wanted: Arc<AtomicBool> = Arc::new(AtomicBool::new(true));
        let is_still_wanted: Arc<AtomicBool> = is_wanted.clone();
        // An error: the OS has no thread to give. `take` then says that nothing
        // was found.
        let _ = std::thread::Builder::new().name("storvald-find".to_string()).spawn(move || {
            search(&files, &words, is_still_wanted, |found| {
                // An error: the page wants other words by now.
                let _ = to_page.send(found);
                waker.wake();
            });
        });
        Search { of_thread, is_wanted }
    }

    /// What was found until now, when that is more than at the last call: all of
    /// it, not what is new.
    pub fn take(&self) -> Option<Found> {
        let mut last: Option<Found> = None;
        loop {
            match self.of_thread.try_recv() {
                Ok(found) => last = Some(found),
                Err(TryRecvError::Disconnected) if last.is_none() => return Some(Found { is_done: true, ..Found::default() }),
                Err(_) => return last,
            }
        }
    }
}

impl Drop for Search {
    fn drop(&mut self) {
        self.is_wanted.store(false, Ordering::Relaxed);
    }
}

/// Looks for `words` in `files` on several threads, and hands what is found to
/// `show`: every `SHOWS_EACH`, and all of it at the end.
fn search(files: &FilesToSearch, words: &Words, is_wanted: Arc<AtomicBool>, mut show: impl FnMut(Found)) {
    let finder: Finder<'_> = Finder::of(words);
    let shared = Shared { next: AtomicUsize::new(0), line_count: AtomicUsize::new(0), is_wanted };
    let count: usize = std::thread::available_parallelism().map_or(1, usize::from).min(THREADS_AT_MOST);
    let (to_all, of_threads) = mpsc::channel();
    let mut found: Vec<(usize, FoundFile)> = Vec::new();
    std::thread::scope(|scope| {
        for _ in 0..count {
            let to_all: Sender<(usize, FoundFile)> = to_all.clone();
            let (finder, shared): (&Finder<'_>, &Shared) = (&finder, &shared);
            scope.spawn(move || files.look(finder, shared, &to_all));
        }
        drop(to_all);
        let (mut shown_at, mut shown): (Instant, usize) = (Instant::now(), 0);
        loop {
            match of_threads.recv_timeout(SHOWS_EACH) {
                Ok(file) => found.push(file),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if shown_at.elapsed() >= SHOWS_EACH && found.len() > shown {
                (shown_at, shown) = (Instant::now(), found.len());
                show(Found::of(found.clone(), false));
            }
        }
    });
    show(Found::of(found, true));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines of `text` with `typed` in them: each with its number, and the
    /// words in brackets.
    fn lines(text: &str, typed: &str) -> Vec<String> {
        let words: Words = Words::of(typed).expect("words");
        lines_with(text, &Finder::of(&words), 100).into_iter().map(|line| format!("{} {}[{}]{}", line.number, line.before, line.words, line.after)).collect()
    }

    /// Red when a line is missed, counted wrong or listed twice, when a small
    /// letter does not find a big one, or a big one finds a small one.
    #[test]
    fn a_line_is_found_once_with_its_number() {
        let text: &str = "fn boss() {\r\n    fire(Boss, boss);\r\n}\n\nBOSS É";
        assert_eq!(lines(text, "boss"), ["1 fn [boss]() {", "2 fire([Boss], boss);", "5 [BOSS] É"]);
        assert_eq!(lines(text, "Boss"), ["2 fire([Boss], boss);"], "a big letter is meant");
        assert_eq!(lines(text, "s é"), ["5 BOS[S É]"], "letters past Z too");
        assert_eq!(lines(text, "}"), ["3 [}]"]);
        assert_eq!(lines(text, "bosses"), [""; 0], "at the text's end");
        assert!(Words::of("  ").is_none() && Words::of("").is_none());
    }

    /// Red when the words of a long line are out of view in a narrow pane, or a
    /// picture's line of 400,000 letters comes whole.
    #[test]
    fn a_long_line_is_cut_around_the_words() {
        let line: String = format!("  {}here{}", "é".repeat(5_000), "x".repeat(5_000));
        let found: Vec<FoundLine> = lines_with(&line, &Finder::of(&Words::of("here").unwrap()), 10);
        let [found] = found.as_slice() else { panic!("{found:?}") };
        assert_eq!((found.before.as_str(), found.after.len()), (format!("…{}", "é".repeat(LETTERS_BEFORE)).as_str(), LETTERS_AFTER));
        assert_eq!(&line[found.at.clone()], "here", "its place is that in the whole line");
    }

    /// The first lines of the first files come, whichever thread is fast, and
    /// the search says that there are more.
    ///
    /// Red when the same words bring other lines at each search.
    #[test]
    fn too_many_lines_are_cut_in_the_files_order() {
        let paths: Arc<Vec<String>> = Arc::new((0..50).map(|at| format!("{at:02}.txt")).collect());
        let typed: HashMap<String, String> = paths.iter().enumerate().map(|(at, path)| (path.clone(), "moon\n".repeat(if at % 7 == 0 { 150 } else { 90 }))).collect();
        let files = FilesToSearch { folder: PathBuf::new(), paths: paths.clone(), typed };
        let search_for = |typed: &str| -> Found {
            let mut last: Option<Found> = None;
            search(&files, &Words::of(typed).unwrap(), Arc::new(AtomicBool::new(true)), |found| last = Some(found));
            last.expect("the end")
        };
        for _ in 0..20 {
            let found: Found = search_for("moon");
            assert_eq!((found.line_count(), found.is_cut, found.is_done), (LINES_AT_MOST, true, true));
            assert_eq!(found.files.iter().map(|file| &file.path).collect::<Vec<_>>(), paths.iter().take(found.files.len()).collect::<Vec<_>>());
        }
        assert_eq!(search_for("sun"), Found { is_done: true, ..Found::default() });
    }

    /// Text that was typed and not saved is looked through in the place of the
    /// file, a file that is no text is left out, and one that is gone stops
    /// nothing.
    #[test]
    fn files_are_read_as_their_pages_show_them() {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_find_in_files_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("the folder can be made");
        let utf_16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("a moon".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        for (name, bytes) in [("a.txt", b"moon on disk".as_slice()), ("b.bin", b"moon\0"), ("c.txt", utf_16.as_slice()), ("d.txt", b"moon")] {
            std::fs::write(folder.join(name), bytes).expect("written");
        }
        let paths: Vec<String> = ["a.txt", "b.bin", "c.txt", "d.txt", "gone.txt"].map(str::to_string).to_vec();
        let files = FilesToSearch { folder: folder.clone(), paths: Arc::new(paths), typed: HashMap::from([("a.txt".to_string(), "typed\nmoon".to_string())]) };
        let search: Search = Search::start(files, Words::of("moon").unwrap(), Waker::for_test(|| {}));
        let started: Instant = Instant::now();
        let found: Found = loop {
            if let Some(found) = search.take().filter(|found| found.is_done) {
                break found;
            }
            assert!(started.elapsed() < Duration::from_secs(20), "the search ends");
            std::thread::sleep(Duration::from_millis(1));
        };
        assert_eq!(found.files.iter().map(|file| (file.path.as_str(), file.lines[0].number)).collect::<Vec<_>>(), [("a.txt", 2), ("c.txt", 1), ("d.txt", 1)]);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
