//! How far an edit reaches: from what is different in the text to all that is
//! made of it.
//!
//! One thing leads to the next. A constant changes another one that is made of
//! it. A field changes the functions that read it, with the closures in them,
//! and those of them that return an `impl Trait` change all that call them.

use base_db::Crate;
use hir_def::include_macro_invoc;
use hir_def::nameres::crate_def_map;
use hir_expand::{ErasedAstId, HirFileId, InFile};
use ide_db::RootDatabase;
use intern::Symbol;
use rustc_hash::FxHashSet;
use span::{AstIdMap, AstIdNode, ErasedFileAstId};
use syntax::SourceFile;
use syntax::ast::{self, AstNode, HasName};
use vfs::FileId;

use super::change::{self, Parts, These, User, users_of, users_of_static, users_of_type};
use super::files::Files;
use super::made::Made;
use super::redo::Redo;
use super::sources::{db_text, parsed};
use crate::world::Read;

/// What edits changed, by place and by name.
#[derive(Default)]
pub struct Edited {
    pub reads: FxHashSet<Read>,
    /// Of functions and constants that stand for something else.
    pub names: Vec<String>,
    /// Of statics that start with another value.
    pub static_names: Vec<String>,
    /// Of types with something else inside.
    pub type_names: Vec<String>,
    /// Of the fields and variants of those.
    pub part_names: Vec<String>,
}

impl Edited {
    /// Adds what is different in a file. Returns whether it is known what has
    /// to do with that.
    ///
    /// `live`: the project's crates.
    pub fn add(&mut self, db: &RootDatabase, live: &[Crate], id: FileId, these: These) -> bool {
        let places = Places::of(db, live, id);
        let parts = Parts::of(&places.tree);
        if places.files.is_empty() {
            return false;
        }
        for function in these.functions.iter().map(|at| &parts.functions[*at]) {
            self.reads.extend(places.all(function).map(Read::Body));
            if function.name().is_some_and(|name| these.names.contains(change::plain(name.text()))) {
                self.reads.extend(places.all(function).map(Read::Head));
            }
        }
        for constant in these.constants.iter().map(|at| &parts.constants[*at]) {
            self.reads.extend(places.all(constant).map(Read::Value));
        }
        for of in these.statics.iter().map(|at| &parts.statics[*at]) {
            self.reads.extend(places.all(of).map(Read::Value));
            self.static_names.extend(of.name().map(|name| change::plain(name.text()).to_string()));
        }
        for ty in these.types.iter().map(|at| &parts.types[*at]) {
            // It makes what it wants of the type.
            if places.has_macro(ty) {
                return false;
            }
            self.reads.extend(places.all(ty).map(Read::Type));
        }
        self.names.extend(these.names);
        self.type_names.extend(these.type_names);
        self.part_names.extend(these.part_names);
        true
    }
}

/// Where rust-analyzer has what is in a file.
pub struct Places<'db> {
    semantics: hir::Semantics<'db, RootDatabase>,
    pub tree: SourceFile,
    ids: &'db AstIdMap,
    /// The file itself, if it is a module, and the macro call of each `include!`
    /// of it. Empty when no code is made of it.
    files: Vec<HirFileId>,
}

impl<'db> Places<'db> {
    /// `live`: the project's crates.
    pub fn of(db: &'db RootDatabase, live: &[Crate], id: FileId) -> Places<'db> {
        let semantics = hir::Semantics::new(db);
        let own: HirFileId = semantics.attach_first_edition(id).into();
        let is_module: bool = live.iter().any(|krate| crate_def_map(db, *krate).modules_for_file(db, id).next().is_some());
        let mut files: Vec<HirFileId> = if is_module { vec![own] } else { Vec::new() };
        for krate in live {
            for (call, file) in include_macro_invoc(db, *krate).values().flatten() {
                if file.file_id(db) == id && !files.contains(&(*call).into()) {
                    files.push((*call).into());
                }
            }
        }
        Places { tree: semantics.parse_guess_edition(id), ids: own.ast_id_map(db), semantics, files }
    }

    pub fn all<'a>(&'a self, item: &impl AstIdNode) -> impl Iterator<Item = ErasedAstId> + 'a {
        let id: ErasedFileAstId = self.ids.ast_id(item).erase();
        self.files.iter().map(move |file| InFile::new(*file, id))
    }

    /// Whether an attribute of the type is a macro.
    fn has_macro(&self, ty: &ast::Adt) -> bool {
        self.files.iter().any(|file| match file {
            HirFileId::FileId(_) => self.semantics.expand_attr_macro(&ast::Item::from(ty.clone())).is_some(),
            // rust-analyzer tells it of modules alone.
            HirFileId::MacroFile(_) => change::has_macro(ty.syntax()),
        })
    }
}

/// To look for the users of more names takes longer than to make everything
/// again.
const MOST_NAMES: usize = 50;

pub struct Reach<'a> {
    pub db: &'a RootDatabase,
    pub live: &'a [Crate],
    pub files: &'a Files,
    pub made: &'a Made,
}

impl Reach<'_> {
    /// All that has to be made again.
    pub fn of(&self, edited: Edited) -> Redo {
        let Edited { reads, names, static_names, type_names, part_names } = edited;
        let reaches_others: bool = !names.is_empty() || !type_names.is_empty();
        let mut redo = Redo { reads, reaches_others, ..Redo::default() };
        // Names whose users are still to be found, and all names so far.
        let mut open: Vec<String> = names;
        self.add_bodies(self.made.broken.clone(), &mut redo, &mut open);
        let mut all: FxHashSet<Symbol> = part_names.iter().map(|name| Symbol::intern(name)).collect();
        if !self.add_types(type_names, &mut open, &mut all) || !self.add_statics(static_names, &mut redo, &mut open) {
            return Redo::everything();
        }
        let of_types: Vec<Read> = self.made.functions_with(&redo).collect();
        self.add_bodies(of_types, &mut redo, &mut open);
        let mut count: usize = 0;
        loop {
            while let Some(name) = open.pop() {
                if !all.insert(Symbol::intern(&name)) {
                    continue;
                }
                count += 1;
                if count > MOST_NAMES || !self.add_users(&name, &mut redo, &mut open) {
                    return Redo::everything();
                }
            }
            let users: Vec<Read> = self.made.users_of(&all).collect();
            self.add_bodies(users, &mut redo, &mut open);
            if open.is_empty() {
                return redo;
            }
        }
    }

    /// Finds the other names of the types, and the constants that have to do
    /// with them. Returns whether all of that is known.
    fn add_types(&self, type_names: Vec<String>, names: &mut Vec<String>, all: &mut FxHashSet<Symbol>) -> bool {
        let mut open: Vec<String> = type_names;
        while let Some(name) = open.pop() {
            // Bodies that have the name of the type: they may give it all its
            // fields, or ask for its size.
            if !all.insert(Symbol::intern(&name)) {
                continue;
            }
            for (_, user) in self.in_files(&name, users_of_type) {
                match user {
                    User::Nothing => {}
                    User::Named(name) => names.push(name),
                    User::Type(name) => open.push(name),
                    User::Static(_) | User::Anything => return false,
                }
            }
        }
        true
    }

    /// Finds the names of all that is made of `name`. Returns whether that is
    /// known.
    fn add_users(&self, name: &str, redo: &mut Redo, open: &mut Vec<String>) -> bool {
        let mut statics: Vec<String> = Vec::new();
        for (file, user) in self.in_files(name, users_of) {
            match user {
                User::Nothing => {}
                User::Named(name) | User::Type(name) => open.push(name),
                User::Static(at) => statics.extend(self.add_static(file, at, redo)),
                User::Anything => return false,
            }
        }
        self.add_statics(statics, redo, open)
    }

    /// Finds what gets its value from these statics. Returns whether all of
    /// that is known.
    fn add_statics(&self, names: Vec<String>, redo: &mut Redo, open: &mut Vec<String>) -> bool {
        let mut left: Vec<String> = names;
        let mut seen: FxHashSet<String> = FxHashSet::default();
        while let Some(name) = left.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            for (file, user) in self.in_files(&name, users_of_static) {
                match user {
                    User::Nothing => {}
                    User::Named(name) => open.push(name),
                    User::Static(at) => left.extend(self.add_static(file, at, redo)),
                    User::Type(_) | User::Anything => return false,
                }
            }
        }
        true
    }

    /// Returns its name.
    fn add_static(&self, file: FileId, at: usize, redo: &mut Redo) -> Option<String> {
        let places = Places::of(self.db, self.live, file);
        let of: ast::Static = Parts::of(&places.tree).statics.swap_remove(at);
        redo.reads.extend(places.all(&of).map(Read::Value));
        of.name().map(|name| change::plain(name.text()).to_string())
    }

    /// `find`: what in one file is made of `name`.
    fn in_files(&self, name: &str, find: fn(&str, &SourceFile, &str) -> Vec<User>) -> Vec<(FileId, User)> {
        let source = self.files.live().filter(|(_, path)| path.extension().is_some_and(|it| it == "rs"));
        let texts = source.map(|(id, _)| (id, db_text(self.db, id)));
        let found = texts.filter(|(_, text)| text.contains(name)).map(|(id, text)| (id, find(name, &parsed(self.db, id), text)));
        found.flat_map(|(id, users)| users.into_iter().map(move |user| (id, user))).collect()
    }

    /// Bodies that are made again. Where a type somewhere else can depend on
    /// one, its name stands for something else.
    fn add_bodies(&self, bodies: Vec<Read>, redo: &mut Redo, open: &mut Vec<String>) {
        for read in bodies {
            if redo.reads.insert(read) {
                open.extend(self.made.name_in_types(read).map(|name| name.as_str().to_string()));
            }
        }
    }
}

#[cfg(test)]
mod tests;
