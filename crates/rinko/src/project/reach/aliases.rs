//! What an edit of a `type Rows = …;` reaches.

use std::collections::BTreeSet;

use base_db::Crate;
use ide_db::RootDatabase;
use rustc_hash::FxHashSet;
use syntax::SourceFile;
use vfs::FileId;

use super::super::change::{self, Parts, These};
use super::super::files::{self, Files};
use super::super::sources::{db_text, parsed};
use super::{Edited, Places};

impl Edited {
    /// Adds what has the name of one of `aliases`. Returns whether that can be told.
    ///
    /// Needed because the alias is no place in the code that is made: a function's
    /// parameter has the type itself.
    pub fn add_users_of_aliases(&mut self, db: &RootDatabase, live: &[Crate], files: &Files) -> bool {
        let mut seen: FxHashSet<String> = FxHashSet::default();
        while let Some(name) = self.aliases.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            // Bodies have to do with it as with a function's name, and constants
            // with its size.
            self.function_names.push(name.clone());
            self.type_names.push(name.clone());
            let source: Vec<FileId> = files.live().filter(|(id, path)| files::is_rust(path) && db_text(db, *id).contains(&name)).map(|(id, _)| id).collect();
            if !source.into_iter().all(|id| self.add_heads_with(db, live, id, &name)) {
                return false;
            }
        }
        true
    }

    /// Of one file.
    fn add_heads_with(&mut self, db: &RootDatabase, live: &[Crate], id: FileId, name: &str) -> bool {
        let tree: SourceFile = parsed(db, id);
        self.aliases.extend(change::aliases_of(name, &tree, db_text(db, id)));
        let parts = Parts::of(&tree);
        let these: Option<These> = These::of_heads(&BTreeSet::from([name.to_string()]), &parts, &tree);
        if these.as_ref().is_some_and(|these| *these == These::default()) {
            return true;
        }
        let places = Places::of(db, live, id);
        // Such as a file of tests, which is another program.
        !places.is_code() || these.is_some_and(|these| self.add_parts(db, live, id, &places, &parts, these))
    }
}
