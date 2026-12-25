//! What a person reads when Rinko panics over a save, and what becomes of the
//! program that runs.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use super::{Ask, News, READS_AGAIN, Settings, run};
use crate::project::Options;

const MAIN: &str = "fn main() {
    let mut at: u32 = 0;
    loop {
        at += 1;
        say(at);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
fn say(at: u32) { println!(\"at = {at} one\"); }
";

/// The first start builds the player, beside other tests that do.
const TIME_TO_SHOW: Duration = Duration::from_secs(400);

/// How many of the next updates of the project in this folder panic.
static FAULTS: Mutex<Option<(PathBuf, u32)>> = Mutex::new(None);

/// Called by `Project::try_update`.
pub fn fault_if_due(folder: &Path) {
    let is_due: bool = FAULTS.lock().unwrap().as_mut().is_some_and(|(of, left)| {
        let is_due: bool = of == folder && *left > 0;
        *left -= u32::from(is_due);
        is_due
    });
    assert!(!is_due, "a fault for a test");
}

/// What a session says.
struct Heard {
    news: Receiver<News>,
    /// Why the program started again, and what failed.
    told: Vec<String>,
    fault_count: u32,
}

impl Heard {
    fn until(&mut self, is_it: impl Fn(&News) -> bool) {
        loop {
            let one: News = self.news.recv_timeout(TIME_TO_SHOW).unwrap();
            match &one {
                News::StartsAgain { why, .. } | News::Failed(why) => self.told.push(why.clone()),
                News::Fault(what) => self.fault_count += u32::from(what.ends_with("a fault for a test")),
                News::Panicked(_) | News::Ended { .. } | News::Mistakes { .. } => panic!("{one:?}"),
                _ => {}
            }
            if is_it(&one) {
                return;
            }
        }
    }

    fn until_shown(&mut self, word: &str) {
        self.until(|news| matches!(news, News::Printed { line, .. } if line.ends_with(word)));
    }
}

#[test]
fn a_panic_of_rinko_is_told_only_when_it_keeps_a_change_out() {
    const KEEPS_OUT: &str = "Rinko can't take in your last change because of a fault in Rinko, and tries again with your next save";
    let folder: PathBuf = std::env::temp_dir().join(format!("rinko-session-faults-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("src")).unwrap();
    std::fs::write(folder.join("Cargo.toml"), "[workspace]\n[package]\nname = \"session-faults\"\nversion = \"0.1.0\"\nedition = \"2024\"\n").unwrap();
    std::fs::write(folder.join("src/main.rs"), MAIN).unwrap();
    let settings = Settings { options: Options::of_test(&folder), reads_output: true, outlives_program: true, ..Settings::default() };
    let (asks, waiting) = mpsc::channel();
    let (to, news): (Sender<News>, Receiver<News>) = mpsc::channel();
    let session = std::thread::spawn(move || run(settings, Some(waiting), move |one| _ = to.send(one)));
    let mut heard = Heard { news, told: Vec::new(), fault_count: 0 };
    heard.until_shown("one");

    let edit = |word: &str| asks.send(Ask::SetText { file: folder.join("src/main.rs"), text: MAIN.replace("one", word) }).unwrap();
    let edit_with_faults = |word: &str, count: u32| {
        *FAULTS.lock().unwrap() = Some((folder.clone(), count));
        edit(word);
    };
    // Rinko tries again at once, and the program goes on.
    edit_with_faults("two", 1);
    heard.until_shown("two");
    assert!(heard.told.is_empty(), "{:?}", heard.told);
    // The project is read again.
    edit_with_faults("three", 2);
    heard.until(|news| matches!(news, News::StartsAgain { .. }));
    heard.until_shown("three");
    assert_eq!(heard.told, [READS_AGAIN]);
    // That does not help, and the program goes on until the next edit does.
    heard.told.clear();
    edit_with_faults("four", 3);
    heard.until(|news| matches!(news, News::Failed(_)));
    edit("five");
    heard.until(|news| matches!(news, News::StartsAgain { .. }));
    heard.until_shown("five");
    assert_eq!(heard.told, [KEEPS_OUT, READS_AGAIN]);
    assert!(heard.fault_count >= 3, "{}", heard.fault_count);
    asks.send(Ask::Quit).unwrap();
    session.join().unwrap().unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
}
