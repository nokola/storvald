//! What a page asks about the disk (`host.files`): to hear when
//! something in a folder changes. The host carries an ask out
//! (`Program::take_files_ask`) and says what changed
//! (`Program::files_changed`).
//!
//! Needed so a page names no watcher of the OS: the loop watches on a
//! thread of its own (cargo feature `file_watch`), and a test says which
//! file changed, with no disk and the same every run.

use std::path::{Path, PathBuf};

use gogo_ui::reload::Refused;

use crate::pages::PageId;

/// One thing a page asked about the disk, for the host to carry out:
/// what `Program::take_files_ask` returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FilesAsk {
    /// Say what changes in this folder and in every folder under it,
    /// with `Program::files_changed`.
    Watch(PathBuf),
    /// Say it no more: no page asks for this folder now.
    StopWatching(PathBuf),
}

/// What a page asks about the disk: `host.files`.
pub struct Files<'a> {
    pub(crate) asks: &'a mut FilesAsks,
    /// Page whose function is running: the page that asks.
    pub(crate) caller: PageId,
}

impl Files<'_> {
    /// Has this page told in `Page::files_changed` of every change in
    /// `folder` and in the folders under it, a file written, made,
    /// renamed or deleted, until the page is gone or asks no more
    /// (`stop_watching`).
    ///
    /// The page hears it some 50 ms after the change, when the writing
    /// has come to rest, and the changes of that time together.
    ///
    /// The first call comes when the watch has begun, a few milliseconds
    /// after this one, with `folder` itself in the list: look at all of it
    /// (again), and no change is missed. This call waits for nothing.
    ///
    /// Asking twice for one folder is asking once.
    ///
    /// Gotcha: a build without the cargo feature `file_watch`, and
    /// Android, watch nothing: the page hears no call, the first one
    /// neither, so a page reads what it shows by itself too. The same for
    /// a folder that is not there, with a line in the log.
    pub fn watch(&mut self, folder: impl AsRef<Path>) {
        self.asks.watch(self.caller, folder.as_ref());
    }

    /// This page hears no more of `folder`. Nothing when it asked for no
    /// such folder.
    pub fn stop_watching(&mut self, folder: impl AsRef<Path>) {
        let (asks, caller): (&mut FilesAsks, PageId) = (&mut *self.asks, self.caller);
        asks.stop(|page, watched| page == caller && watched == folder.as_ref());
    }

    /// Every page of the program follows its `.gogo` file in `folder` from
    /// the next frame on: what the file says there shows, and so does each
    /// save (`Program::follow_page_files_in`).
    ///
    /// Needed by a program that changes its own pages: it finds the folder
    /// they are in while it runs, a release build too.
    ///
    /// Gotcha: a build without the cargo feature `hot-reload` follows
    /// nothing.
    pub fn follow_page_files_in(&mut self, folder: impl AsRef<Path>) {
        self.asks.page_files = Some(folder.as_ref().to_path_buf());
    }

    /// An open page whose `.gogo` file was saved with something the page
    /// cannot show: the file, and why, an error at its line or a change that
    /// needs the program built again. The page shows the file as it was
    /// before. `None` while every open page shows its file.
    ///
    /// Needed by a program that follows its page files (`follow_page_files_in`)
    /// and has a window: nobody sees its console, where the reason goes too.
    pub fn page_file_not_shown(&self) -> Option<&Refused> {
        self.asks.not_shown.last().map(|(_, refused)| refused)
    }
}

/// The program's asks about the disk the host has not taken yet, and who
/// hears of which folder.
#[derive(Default)]
pub(crate) struct FilesAsks {
    /// Asks the host has not taken yet, oldest first. Grows at the first
    /// ask: a program that never asks allocates nothing.
    pub(crate) to_take: Vec<FilesAsk>,
    /// Each page that asked, with its folder.
    watched: Vec<(PageId, PathBuf)>,
    /// The folder the program's pages follow their files in from the next
    /// frame (`Files::follow_page_files_in`), which the program takes, not the
    /// host.
    pub(crate) page_files: Option<PathBuf>,
    /// Each open page that cannot show its file, with why, the last one
    /// saved last (`Files::page_file_not_shown`).
    not_shown: Vec<(PageId, Refused)>,
}

impl FilesAsks {
    fn watch(&mut self, page: PageId, folder: &Path) {
        if self.watched.iter().any(|(of, watched)| *of == page && watched == folder) {
            return;
        }
        // The host watches a folder once, however many pages ask for it.
        if !self.watched.iter().any(|(_, watched)| watched == folder) {
            self.to_take.push(FilesAsk::Watch(folder.to_path_buf()));
        }
        self.watched.push((page, folder.to_path_buf()));
    }

    /// Takes off every ask `is_it` answers yes for. A folder no page asks
    /// for after that is watched no more.
    fn stop(&mut self, is_it: impl Fn(PageId, &Path) -> bool) {
        let mut at: usize = 0;
        while at < self.watched.len() {
            if !is_it(self.watched[at].0, &self.watched[at].1) {
                at += 1;
                continue;
            }
            let (_, folder): (PageId, PathBuf) = self.watched.remove(at);
            if !self.watched.iter().any(|(_, watched)| *watched == folder) {
                self.to_take.push(FilesAsk::StopWatching(folder));
            }
        }
    }

    /// Whether `page` shows its file: `None`, or why it cannot.
    pub(crate) fn set_not_shown(&mut self, page: PageId, why: Option<Refused>) {
        self.not_shown.retain(|(of, _)| *of != page);
        self.not_shown.extend(why.map(|why| (page, why)));
    }

    /// Forgets a page that is gone.
    pub(crate) fn forget(&mut self, page: PageId) {
        self.set_not_shown(page, None);
        if !self.watched.is_empty() {
            self.stop(|of, _| of == page);
        }
    }

    /// Each page that asked for a folder one of `changed` lies in, with
    /// the ones that do, in the order the pages asked.
    pub(crate) fn hearers(&self, changed: &[PathBuf]) -> Vec<(PageId, Vec<PathBuf>)> {
        let mut out: Vec<(PageId, Vec<PathBuf>)> = Vec::new();
        for (page, _) in &self.watched {
            if out.iter().any(|(of, _)| of == page) {
                continue;
            }
            let of_page: Vec<PathBuf> = changed.iter().filter(|path| self.watched.iter().any(|(of, folder)| of == page && path.starts_with(folder))).cloned().collect();
            out.push((*page, of_page));
        }
        out.retain(|(_, of_page)| !of_page.is_empty());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two pages that ask for one folder are one watch, which ends with
    /// the last of them; each hears what lies in its own folders.
    #[test]
    fn a_folder_is_watched_once_and_until_its_last_page_is_gone() {
        let (one, two): (PageId, PageId) = (PageId::from_index(1), PageId::from_index(2));
        let (game, art): (PathBuf, PathBuf) = (PathBuf::from("game"), PathBuf::from("art"));
        let mut asks: FilesAsks = FilesAsks::default();
        Files { asks: &mut asks, caller: one }.watch(&game);
        Files { asks: &mut asks, caller: one }.watch(&game);
        Files { asks: &mut asks, caller: two }.watch(&game);
        Files { asks: &mut asks, caller: two }.watch(&art);
        assert_eq!(asks.to_take, [FilesAsk::Watch(game.clone()), FilesAsk::Watch(art.clone())]);
        asks.to_take.clear();

        let (plan, hero, other): (PathBuf, PathBuf, PathBuf) = (game.join("docs/plan.md"), art.join("hero.png"), PathBuf::from("gamester/a.txt"));
        assert_eq!(asks.hearers(&[plan.clone(), hero.clone(), other]), [(one, vec![plan.clone()]), (two, vec![plan, hero])]);

        asks.forget(two);
        assert_eq!(asks.to_take, [FilesAsk::StopWatching(art)], "page one still asks for the other");
        asks.to_take.clear();
        Files { asks: &mut asks, caller: one }.stop_watching(&game);
        Files { asks: &mut asks, caller: one }.stop_watching(&game);
        assert_eq!(asks.to_take, [FilesAsk::StopWatching(game)]);
    }
}
