//! What a program prints, as news.

use std::io::{BufRead, BufReader, Read};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::News;

/// How long the last lines of a program that is over may take. Needed because
/// another program that it started can hold its output open.
const TIME_FOR_REST: Duration = Duration::from_secs(1);

/// The output of one program, which threads read.
#[derive(Default)]
pub(super) struct Printed {
    /// Whether it is told.
    is_heard: Arc<AtomicBool>,
    readers: Vec<JoinHandle<()>>,
}

impl Printed {
    pub fn new() -> Printed {
        Printed { is_heard: Arc::new(AtomicBool::new(true)), readers: Vec::new() }
    }

    /// Tells each line of `from`. Reads on after `stop`: when nobody takes what a
    /// program prints, its next `println!` panics, and it may be saving.
    pub fn read(&mut self, from: Option<impl Read + Send + 'static>, is_error: bool, on_news: impl Fn(News) + Send + 'static) {
        let Some(from) = from else { return };
        let is_heard: Arc<AtomicBool> = self.is_heard.clone();
        self.readers.push(thread::spawn(move || {
            let mut from = BufReader::new(from);
            let mut line: Vec<u8> = Vec::new();
            while from.read_until(b'\n', &mut line).is_ok_and(|count| count > 0) {
                if is_heard.load(Ordering::Relaxed) {
                    on_news(News::Printed { line: String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']).to_string(), is_error });
                }
                line.clear();
            }
        }));
    }

    /// Tells no more of it: another program takes its place.
    pub fn stop(&self) {
        self.is_heard.store(false, Ordering::Relaxed);
    }

    /// Whether it is told still, for another thread.
    pub fn is_heard(&self) -> impl Fn() -> bool + Send + Sync + 'static {
        let is_heard: Arc<AtomicBool> = self.is_heard.clone();
        move || is_heard.load(Ordering::Relaxed)
    }

    /// Returns once all is told that the program printed, which is over.
    ///
    /// Needed because its last lines can still be on their way by then, and end
    /// with the process if Rinko does.
    pub fn wait_for_rest(&self) {
        let until: Instant = Instant::now() + TIME_FOR_REST;
        while self.readers.iter().any(|reader| !reader.is_finished()) && Instant::now() < until {
            thread::sleep(Duration::from_millis(1));
        }
    }
}
