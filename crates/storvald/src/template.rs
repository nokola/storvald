//! The template a new project starts from: a folder of `templates/` in
//! Storvald's repository, with a `recipe.md` that Claude follows
//! (`system/skills/new-project`).
//!
//! It comes from GitHub at each new project, a second and a half for one
//! folder.
//!
//! Needed from there and not from inside this program: a better template is
//! every Storvald's at once. And fetched by Storvald, not by Claude: that costs
//! no tokens, goes the same way each time, and what fails is said on the page
//! where the person can press Create again.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};

use turbodot::Waker;

use crate::file_names::delete_for_good;
use crate::programs::Programs;
use crate::project_setup::copy_missing;
use crate::update::REPOSITORY;

/// Where a new project has its recipe, until Claude is done with it.
pub const RECIPE: &str = ".storvald/recipe.md";

/// A template on this PC. Its folder, a temporary one, is deleted with it.
#[derive(Debug)]
pub struct Template {
    /// What was fetched of the repository.
    checkout: PathBuf,
    name: &'static str,
}

impl Template {
    /// Fetches the template `name` on a thread, and wakes the window once it is
    /// there.
    ///
    /// Returns where it comes, or why there is none, in words for the person.
    /// Dropped, what comes is deleted.
    pub fn fetch(programs: Arc<dyn Programs>, waker: Waker, name: &'static str) -> Receiver<Result<Template, String>> {
        static FETCHES: AtomicU32 = AtomicU32::new(0);
        let (to_page, of_thread) = mpsc::channel();
        let checkout: PathBuf = std::env::temp_dir().join(format!("storvald-template-{}-{}", std::process::id(), FETCHES.fetch_add(1, Ordering::Relaxed)));
        // An error: the OS has no thread to give, and the page hears that
        // nobody answers.
        let _ = std::thread::Builder::new().name("storvald-template".to_string()).spawn(move || {
            let template: Template = Template { checkout, name };
            let fetched: Result<(), String> = programs.fetch_folder(REPOSITORY, &format!("templates/{name}"), &template.checkout);
            // An error: the page is gone, and the template goes with it.
            let _ = to_page.send(fetched.map(|()| template));
            waker.wake();
        });
        of_thread
    }

    /// Copies it into the new project in `project`, its recipe as `RECIPE`.
    ///
    /// Returns why it could not, in words for the person.
    pub fn put_into(&self, project: &Path) -> Result<(), String> {
        copy_missing(&self.checkout.join("templates").join(self.name), project)?;
        let recipe: PathBuf = project.join(RECIPE);
        std::fs::create_dir_all(recipe.parent().expect("it lies in a folder")).and_then(|()| std::fs::rename(project.join("recipe.md"), &recipe)).map_err(|why| format!("{}: {why}", recipe.display()))
    }
}

impl Drop for Template {
    fn drop(&mut self) {
        // An error: it stays with the PC's other temporary files.
        let _ = delete_for_good(&self.checkout);
    }
}
