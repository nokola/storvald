//! Folders that tests write into: one of its own for each test, deleted when
//! the test has passed.

use std::cell::{Cell, RefCell};
use std::panic;
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{Duration, Instant};

/// An empty folder in the system's temporary folder, for the test that asks. A
/// test that failed leaves its folder there, for a look at what it wrote.
///
/// Needed because every run left some hundred folders behind: tens of thousands
/// after a few weeks.
///
/// `name`: this test's own, among all that run at once.
///
/// WARNING: Call it on the test's own thread, for the folder goes as that
/// thread ends. By then the test has dropped everything that has a file open.
pub fn own_folder(name: &str) -> PathBuf {
    static HEARS_PANICS: Once = Once::new();
    HEARS_PANICS.call_once(|| {
        let tell = panic::take_hook();
        panic::set_hook(Box::new(move |panic| {
            // Not in a thread that ends: it has no more values of its own.
            _ = HAS_PANICKED.try_with(|it| it.set(true));
            tell(panic);
        }));
    });
    let folder: PathBuf = std::env::temp_dir().join(format!("storvald_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the temporary folder can be written");
    FOLDERS.with_borrow_mut(|folders| folders.0.push(folder.clone()));
    folder
}

thread_local! {
    static HAS_PANICKED: Cell<bool> = const { Cell::new(false) };
    static FOLDERS: RefCell<Folders> = const { RefCell::new(Folders(Vec::new())) };
}

/// The folders of the test that runs on this thread.
struct Folders(Vec<PathBuf>);

impl Drop for Folders {
    fn drop(&mut self) {
        if !HAS_PANICKED.try_with(Cell::get).unwrap_or(false) {
            self.0.iter().for_each(|folder| delete(folder));
        }
    }
}

/// A program that the test started can take a moment to end, and Windows keeps
/// the folder it runs in until then.
fn delete(folder: &Path) {
    const LONGEST: Duration = Duration::from_secs(5);
    let started: Instant = Instant::now();
    while std::fs::remove_dir_all(folder).is_err() && folder.exists() && started.elapsed() < LONGEST {
        std::thread::sleep(Duration::from_millis(20));
    }
}
