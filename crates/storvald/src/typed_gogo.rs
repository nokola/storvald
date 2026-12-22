//! What the open `.gogo` files say that are typed in and not saved yet, for
//! the pages made from them (`preview_page.rs`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The texts of files, each by its whole path.
pub type Texts = HashMap<PathBuf, Arc<str>>;

/// The `.gogo` files that were typed in, in this run of Storvald.
///
/// Needed here and not in each file's page, because a page is made from more
/// files than its own: a color typed in `look.gogo` shows in every page beside
/// it that `uses` it, before any save.
#[derive(Debug, Default)]
pub struct TypedGogo {
    files: HashMap<PathBuf, Typed>,
    /// How many changes there were: the number of the last one.
    changes: u64,
}

#[derive(Debug)]
struct Typed {
    /// What it says now. `None`: what the disk does.
    text: Option<Arc<str>>,
    /// The number of its last change.
    change: u64,
}

impl TypedGogo {
    /// The person typed in `file`, which says `text` now.
    pub fn put(&mut self, file: PathBuf, text: &str) {
        if self.files.get(&file).is_none_or(|typed| typed.text.as_deref() != Some(text)) {
            self.changes += 1;
            self.files.insert(file, Typed { text: Some(Arc::from(text)), change: self.changes });
        }
    }

    /// The disk holds what `file` says: it was saved, or what was typed in it
    /// was undone.
    pub fn saved(&mut self, file: &Path) {
        if let Some(typed) = self.files.get_mut(file).filter(|typed| typed.text.is_some()) {
            self.changes += 1;
            *typed = Typed { text: None, change: self.changes };
        }
    }

    /// How many changes there were.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    /// The files that changed since there were `changes` changes.
    pub fn changed_since(&self, changes: u64) -> impl Iterator<Item = &Path> {
        self.files.iter().filter(move |(_, typed)| typed.change > changes).map(|(file, _)| file.as_path())
    }

    /// What `file` says, when that is not on the disk.
    pub fn text_of(&self, file: &Path) -> Option<Arc<str>> {
        self.files.get(file)?.text.clone()
    }

    /// The texts that are not on the disk.
    pub fn texts(&self) -> Texts {
        self.files.iter().filter_map(|(file, typed)| Some((file.clone(), typed.text.clone()?))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a change is missed, or one that changed nothing counts, and
    /// each page is made again for it.
    #[test]
    fn a_change_is_told_once() {
        let mut typed: TypedGogo = TypedGogo::default();
        let (look, menu): (PathBuf, PathBuf) = (PathBuf::from("ui/look.gogo"), PathBuf::from("ui/menu.gogo"));
        typed.saved(&look);
        assert_eq!(typed.changes(), 0, "nobody typed in it");
        typed.put(look.clone(), "a");
        typed.put(menu.clone(), "b");
        typed.put(look.clone(), "a");
        assert_eq!(typed.changes(), 2);
        assert_eq!(typed.changed_since(1).collect::<Vec<_>>(), [menu.as_path()]);
        assert_eq!(typed.texts().get(&look).map(|text| &**text), Some("a"));
        typed.saved(&look);
        typed.saved(&look);
        assert_eq!((typed.changes(), typed.changed_since(2).collect::<Vec<_>>()), (3, vec![look.as_path()]));
        assert_eq!(typed.texts().keys().collect::<Vec<_>>(), [&menu]);
    }
}
