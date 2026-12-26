//! How far an edit reaches: from what is different in the text to all that is
//! made of it.
//!
//! One thing leads to the next. A constant changes another one that is made of
//! it. A field changes the functions that read it, with the closures in them,
//! and those of them that return an `impl Trait` change all that call them.

mod aliases;
mod crates;
mod new_items;
mod one_function;
mod places;
mod stars;
#[cfg(test)]
mod tests;
mod within;

use std::cell::RefCell;
use std::collections::BTreeSet;

use base_db::Crate;
use hir_expand::{ErasedAstId, HirFileId, InFile};
use ide_db::RootDatabase;
use intern::Symbol;
use rustc_hash::{FxHashMap, FxHashSet};
use span::ErasedFileAstId;
use syntax::ast::{self, AstNode, HasName};
use syntax::{SourceFile, TextSize};
use vfs::FileId;

use super::bodies::{BodyNames, Cause};
use super::change::{self, Block, Digest, Had, NamesFromOutside, OtherDerives, OtherImport, Parts, SearchFor, These, User, users_of, users_of_one, users_of_static, users_of_type};
use super::files::{self, Files};
use super::made::Made;
use super::redo::Redo;
use super::sources::{db_text, parsed, parsed_in_program, text_in_program};
use crate::world::{CrateSet, Read};
use one_function::OneFunction;
use within::Within;

pub use crates::{CratesOfFiles, with_users};
pub use places::Places;

/// What edits changed, by place and by name.
#[derive(Default)]
pub struct Edited {
    pub reads: FxHashSet<Read>,
    /// Of functions and constants that stand for something else.
    pub names: Vec<String>,
    /// Of functions that are not `const`, and are new, gone or found by other
    /// calls.
    pub function_names: Vec<String>,
    /// Functions with other parameters, that return another type, or one that
    /// nobody has written out.
    pub called: Vec<ErasedAstId>,
    /// Of those with another value alone.
    pub value_names: Vec<String>,
    /// See `Cause::Returned`.
    pub returned: Vec<(String, ErasedAstId)>,
    /// Those that start with another value.
    pub statics: Vec<StaticPlace>,
    /// Of types with something else inside.
    pub type_names: Vec<String>,
    /// Each `type Rows = …;` that stands for another type, until
    /// `add_users_of_aliases`.
    aliases: Vec<String>,
    pub derives: Vec<(ErasedAstId, OtherDerives)>,
    /// Variants that are new or gone, each after the name of its enum.
    pub variants: Vec<(String, String)>,
    /// Of what a file takes from elsewhere.
    pub imports: Vec<(FileId, OtherImport)>,
    /// Of modules, types, traits and statics that are new or gone in a file.
    pub new_names: Vec<(FileId, String)>,
    /// What the file had by those of them that it had before.
    pub known_names: FxHashMap<(FileId, String), Had>,
    /// Files with a `use …::*` less.
    pub lost_stars: FxHashSet<FileId>,
    /// Functions that a type has for a trait now and did not before, or the
    /// other way round, or that have another head.
    pub trait_names: Vec<String>,
    /// Those that a type did not have at all, or that have another head: a call by
    /// this name in a body can be one of them.
    pub method_names: Vec<String>,
}

impl Edited {
    /// Adds what is different in a file. Returns whether it is known what has
    /// to do with that.
    ///
    /// `live`: the project's crates.
    pub fn add(&mut self, db: &RootDatabase, live: &[Crate], id: FileId, these: These) -> bool {
        let places = Places::of(db, live, id);
        let parts = Parts::of(&places.tree);
        if !places.is_code() || these.types_to_ask_for.iter().any(|at| places.has_macro(&parts.types[*at])) {
            return false;
        }
        if these.stars.iter().any(|star| star.is_gone) {
            self.lost_stars.insert(id);
        }
        let Some(these) = these.with_names_of_stars(db, live, id) else { return false };
        let of_heads: Option<These> = if these.heads.is_empty() { Some(These::default()) } else { These::of_heads(&these.heads, &parts, &places.tree) };
        of_heads.is_some_and(|of_heads| [of_heads, these].into_iter().all(|these| self.add_parts(db, live, id, &places, &parts, these)))
    }

    fn add_parts(&mut self, db: &RootDatabase, live: &[Crate], id: FileId, places: &Places<'_>, parts: &Parts, these: These) -> bool {
        for function in these.functions.iter().map(|at| &parts.functions[*at]) {
            self.reads.extend(places.all(function).map(Read::Body).chain(places.inside(function.syntax())));
            let is_among = |names: &BTreeSet<String>| function.name().is_some_and(|name| names.contains(change::plain(name.text())));
            if is_among(&these.names) || is_among(&these.function_names) || is_among(&these.method_names) {
                self.reads.extend(places.all(function).map(Read::Head));
            }
        }
        for function in these.called.iter().map(|at| &parts.functions[*at]) {
            self.reads.extend(places.all(function).map(Read::Head));
            self.called.extend(places.all(function));
        }
        for function in these.returned.iter().map(|at| &parts.functions[*at]) {
            let name: Option<String> = function.name().map(|name| change::plain(name.text()).to_string());
            self.returned.extend(name.iter().flat_map(|name| places.all(function).map(|place| (name.clone(), place))));
        }
        for constant in these.constants.iter().map(|at| &parts.constants[*at]) {
            self.reads.extend(places.all(constant).map(Read::Value).chain(places.inside(constant.syntax())));
        }
        for of in these.statics.iter().map(|at| &parts.statics[*at]) {
            self.reads.extend(places.all(of).map(Read::Value).chain(places.inside(of.syntax())));
            self.statics.extend(StaticPlace::of(id, of));
        }
        for ty in these.types.iter().map(|at| &parts.types[*at]) {
            // It makes what it wants of the type.
            if places.has_macro(ty) {
                return false;
            }
            self.reads.extend(places.all(ty).map(Read::Type));
        }
        for other in &these.derives {
            let ty: &ast::Adt = &parts.types[other.at];
            if places.has_macro(ty) {
                return false;
            }
            self.derives.extend(places.all(ty).map(|place| (place, other.clone())));
            if other.has_macro {
                self.reads.extend(places.all(ty).map(Read::Type));
                let Some(names) = places.names_by_macros(ty) else { return false };
                self.trait_names.extend(names.iter().cloned());
                self.method_names.extend(names);
            }
        }
        for block in these.impls.iter().map(|at| &parts.blocks[*at]) {
            let Some(names) = places.names_in_trait(block) else { return false };
            self.trait_names.extend(names.iter().cloned());
            self.method_names.extend(names);
        }
        for block in these.tables.iter().map(|at| &parts.blocks[*at]) {
            if let Block::Trait(of) = block {
                self.reads.extend(places.all(of).map(Read::Type));
            }
        }
        for path in &these.lost_traits {
            let Some(names) = within::names_in_trait(db, live, id, path) else { return false };
            self.trait_names.extend(names.iter().cloned());
            self.method_names.extend(names);
        }
        self.add_names(id, these);
        true
    }

    /// The same for a file that is another one now. With the default digest as
    /// `old`, its code is new in the program: what names its module is not among
    /// this.
    pub fn add_changed(&mut self, db: &RootDatabase, live: &[Crate], id: FileId, old: &Digest, new: &Digest) -> bool {
        let gone: Vec<ErasedFileAstId> = old.gone_in(new);
        if !gone.is_empty() {
            Places::of(db, live, id).files.iter().for_each(|file| self.add_out_of_date(*file, &gone));
        }
        old.changed(new).is_some_and(|these| {
            self.known_names.extend(these.new_names.iter().filter_map(|name| Some(((id, name.clone()), old.had(name)?))));
            self.add(db, live, id, these)
        })
    }

    /// The same for one whose code is gone from the program.
    pub fn add_gone(&mut self, id: FileId, file: HirFileId, old: &Digest) -> bool {
        self.add_out_of_date(file, &old.gone_in(&Digest::default()));
        let these: Option<These> = old.changed(&Digest::default()).filter(|these| these.lost_traits.is_empty());
        self.known_names.extend(these.iter().flat_map(|these| &these.new_names).filter_map(|name| Some(((id, name.clone()), old.had(name)?))));
        these.map(|these| self.add_names(id, these)).is_some()
    }

    /// Needed because the program takes in nothing while there are mistakes. By
    /// the time it does, something else can have the place of what is gone.
    fn add_out_of_date(&mut self, file: HirFileId, gone: &[ErasedFileAstId]) {
        for place in gone.iter().map(|id| InFile::new(file, *id)) {
            self.reads.extend([Read::Body(place), Read::Head(place), Read::Value(place), Read::Type(place)]);
        }
    }

    fn add_names(&mut self, id: FileId, these: These) {
        self.trait_names.extend(these.trait_names);
        self.method_names.extend(these.method_names);
        self.new_names.extend(these.new_names.into_iter().map(|name| (id, name)));
        self.names.extend(these.names);
        self.function_names.extend(these.function_names);
        self.value_names.extend(these.value_names);
        self.type_names.extend(these.type_names);
        self.aliases.extend(these.aliases);
        self.variants.extend(these.variants);
        self.imports.extend(these.imports.into_iter().map(|one| (id, one)));
    }
}

/// A static of the project.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct StaticPlace {
    file: FileId,
    start: TextSize,
    name: String,
}

impl StaticPlace {
    fn of(file: FileId, of: &ast::Static) -> Option<StaticPlace> {
        Some(StaticPlace { file, start: of.syntax().text_range().start(), name: change::plain(of.name()?.text()).to_string() })
    }
}

/// For each file that was searched, until it is edited: where to look at all.
#[derive(Default)]
pub struct Searched {
    names: RefCell<FxHashMap<FileId, NamesFromOutside>>,
    /// See `change::stars`.
    stars: RefCell<FxHashMap<FileId, Option<Vec<String>>>>,
}

impl Searched {
    pub fn forget(&mut self, file: FileId) {
        self.names.get_mut().remove(&file);
        self.stars.get_mut().remove(&file);
    }
}

pub struct Reach<'a> {
    pub db: &'a RootDatabase,
    pub live: &'a [Crate],
    pub files: &'a Files,
    pub made: &'a Made,
    /// Of this edit: rust-analyzer has just read them.
    pub edited: Vec<FileId>,
    pub searched: &'a Searched,
    pub crates_of_files: &'a CratesOfFiles,
    /// The crates with the edited files, and all that use them.
    pub crates: CrateSet,
}

impl Reach<'_> {
    /// All that has to be made again.
    pub fn of(self, edited: Edited) -> Redo {
        let crates: CrateSet = self.crates;
        let Edited { reads, names, function_names, called, value_names, returned, statics, type_names, derives, variants, imports, new_names, known_names, lost_stars, trait_names, method_names, aliases: _ } = edited;
        let reaches_others: bool = [&names, &function_names, &value_names, &type_names, &trait_names].iter().any(|names| !names.is_empty()) || !called.is_empty() || !returned.is_empty() || !new_names.is_empty() || !derives.is_empty();
        let trait_names: FxHashSet<Symbol> = trait_names.iter().map(|name| Symbol::intern(name)).collect();
        let mut search = Search { reach: self, redo: Redo { crates, reads, reaches_others, trait_names, ..Redo::default() }, open: Vec::new(), meanings: FxHashSet::default(), values: FxHashSet::default(), called: FxHashSet::default(), returned: FxHashSet::default(), types: FxHashSet::default() };
        names.iter().for_each(|name| search.add(Cause::Meaning(Symbol::intern(name))));
        function_names.iter().for_each(|name| search.add(Cause::Function(Symbol::intern(name))));
        called.into_iter().for_each(|function| search.add(Cause::Called(function)));
        value_names.iter().for_each(|name| search.add(Cause::Value(Symbol::intern(name))));
        returned.into_iter().for_each(|(name, function)| search.add(Cause::Returned(Symbol::intern(&name), function)));
        search.meanings.extend(method_names.iter().map(|name| Symbol::intern(name)));
        search.types = search.redo.reads.iter().filter(|read| matches!(read, Read::Type(_))).map(|read| read.place()).collect();
        search.variants(variants);
        search.derives(derives);
        if search.types(type_names) && search.statics(statics) && search.imports(imports) && search.new_items(new_names, &known_names, &lost_stars) && search.all() { search.redo } else { Redo::everything_of(crates) }
    }

    /// The source files of `crates` with this word in them, each with its text. Not one
    /// that the program has no code of, such as a module of tests.
    fn files_with<'a>(&'a self, word: &'a str) -> impl Iterator<Item = (FileId, &'a str)> {
        let source = self.files.live().filter(|(id, path)| files::is_rust(path) && self.is_reached(*id));
        source.map(|(id, _)| (id, db_text(self.db, id))).filter(move |(_, text)| text.contains(word))
    }

    fn is_reached(&self, file: FileId) -> bool {
        self.crates_of_files.of(file).has_one_of(self.crates)
    }

    fn has_star(&self, file: FileId) -> bool {
        change::has_star(parsed_in_program(self.db, self.live, file).syntax())
    }

    /// What in the files is made of `name`. `find` looks for it in one.
    fn in_files<T>(&self, name: &str, search: SearchFor, find: impl Fn(FileId, &SourceFile, &str) -> Vec<T>) -> Vec<(FileId, T)> {
        let mut searched = self.searched.names.borrow_mut();
        let mut can_find = |id: FileId| self.edited.contains(&id) || searched.entry(id).or_insert_with(|| NamesFromOutside::of(&parsed_in_program(self.db, self.live, id))).has(name, search);
        let files: Vec<FileId> = self.files_with(name).map(|(id, _)| id).filter(|id| can_find(*id)).collect();
        // Each name has the same place in the whole file.
        let found = files.into_iter().map(|id| (id, find(id, &parsed(self.db, id), &text_in_program(self.db, self.live, id))));
        found.flat_map(|(id, users)| users.into_iter().map(move |user| (id, user))).collect()
    }
}

/// Goes from one thing to the next. What returns a `bool` says whether all that
/// it had to find is known.
struct Search<'a> {
    reach: Reach<'a>,
    redo: Redo,
    /// Those whose users are still to be found.
    open: Vec<Cause>,
    /// All so far.
    meanings: FxHashSet<Symbol>,
    values: FxHashSet<Symbol>,
    called: FxHashSet<ErasedAstId>,
    /// With each name that a `use` gives one.
    returned: FxHashSet<(Symbol, ErasedAstId)>,
    /// Where the types are written that have something else inside.
    types: FxHashSet<ErasedAstId>,
}

impl Search<'_> {
    fn add(&mut self, one: Cause) {
        let is_new: bool = match &one {
            Cause::Meaning(name) | Cause::Function(name) => self.meanings.insert(name.clone()),
            Cause::Called(function) => self.called.insert(*function),
            Cause::Value(name) => self.values.insert(name.clone()),
            Cause::Returned(name, function) => self.returned.insert((name.clone(), *function)),
        };
        if is_new {
            self.open.push(one);
        }
    }

    fn all(&mut self) -> bool {
        self.bodies(self.reach.made.broken.clone());
        self.users_of_types();
        loop {
            while let Some(one) = self.open.pop() {
                if !self.users(&one) {
                    return false;
                }
            }
            self.users_in_bodies();
            if self.open.is_empty() {
                return true;
            }
        }
    }

    /// What code returns can be something else where a type is, or where the type
    /// has another function for a trait. That code itself is made again for what
    /// it reads.
    fn users_of_types(&mut self) {
        let types = self.redo.reads.iter().copied().filter(|read| matches!(read, Read::Type(_)));
        let decided = Redo { crates: self.redo.crates, reads: types.collect(), trait_names: self.redo.trait_names.clone(), ..Redo::default() };
        if !decided.is_nothing() {
            self.reach.made.functions_with(self.reach.db, &decided).iter().for_each(|read| self.cause_of(read));
        }
    }

    /// What others can see of this body is something else.
    fn cause_of(&mut self, body: &Read) {
        if let Some(own) = self.reach.made.names().get(body).and_then(|names| names.own.clone()) {
            self.add(own);
        }
    }

    /// What is made of this one outside of bodies.
    fn users(&mut self, of: &Cause) -> bool {
        let db: &RootDatabase = self.reach.db;
        let (name, function): (&Symbol, Option<ErasedAstId>) = match of {
            Cause::Called(_) => return true,
            Cause::Function(name) => {
                let find = |_, file: &SourceFile, text: &str| change::aliases_of(name.as_str(), file, text);
                let aliases: Vec<String> = self.reach.in_files(name.as_str(), SearchFor::Values, find).into_iter().map(|(_, other)| other).collect();
                aliases.iter().for_each(|other| self.add(Cause::Function(Symbol::intern(other))));
                return true;
            }
            Cause::Meaning(name) | Cause::Value(name) => (name, None),
            Cause::Returned(name, function) => (name, Some(*function)),
        };
        let one: Option<OneFunction<'_>> = function.and_then(|function| OneFunction::at(db, function));
        let find = |id: FileId, file: &SourceFile, text: &str| match &one {
            Some(one) => users_of_one(name.as_str(), &one.parse(id), text, |token| one.is_another(token)),
            None => users_of(name.as_str(), file, text),
        };
        let mut statics: Vec<StaticPlace> = Vec::new();
        for (file, user) in self.reach.in_files(name.as_str(), SearchFor::Values, find) {
            match user {
                User::Nothing => {}
                User::Alias(other) => self.add(of.with_name(Symbol::intern(&other))),
                User::Value(constant) => self.add(Cause::Value(Symbol::intern(&constant))),
                User::Static(of) => statics.extend(self.static_in(file, &of)),
                User::Anything => return false,
            }
        }
        self.statics(statics)
    }

    /// Bodies that have to do with what changed. Those that only use a value say
    /// so themselves, but a constant gives what it makes of it to others.
    fn users_in_bodies(&mut self) {
        let mut found: Vec<Read> = Vec::new();
        let mut values: Vec<Cause> = Vec::new();
        let (returned_names, returned): (FxHashSet<Symbol>, FxHashSet<ErasedAstId>) = self.returned.iter().cloned().unzip();
        let is_reached = |read: &Read| self.reach.is_reached(read.place().file_id.original_file_respecting_includes(self.reach.db).file_id(self.reach.db));
        for (read, names) in self.reach.made.names() {
            let has = |names: &[Symbol], changed: &FxHashSet<Symbol>| !changed.is_empty() && names.iter().any(|name| changed.contains(name));
            let has_place = |places: &[ErasedAstId], changed: &FxHashSet<ErasedAstId>| !changed.is_empty() && places.iter().any(|place| changed.contains(place));
            if has(&names.all, &self.meanings) || has(&names.in_lengths, &self.values) || has(&names.in_lengths, &returned_names) || has_place(&names.functions, &self.called) || has_place(&names.types, &self.types) {
                found.extend(Some(*read).filter(is_reached));
            } else if let Some(own @ (Cause::Value(_) | Cause::Returned(..))) = &names.own
                && (has(&names.all, &self.values) || has_place(&names.functions, &returned))
                && is_reached(read)
            {
                values.push(own.clone());
            }
        }
        values.into_iter().for_each(|one| self.add(one));
        self.bodies(found);
    }

    /// Bodies that are made again. One that others can see something of changes
    /// its name.
    fn bodies(&mut self, bodies: Vec<Read>) {
        for read in bodies {
            if self.redo.reads.insert(read) {
                self.cause_of(&read);
            }
        }
    }

    /// Finds the bodies that can see what a file has other `use`s for.
    fn imports(&mut self, imports: Vec<(FileId, OtherImport)>) -> bool {
        let db = self.reach.db;
        let mut left = imports;
        while let Some((file, _)) = left.first().cloned() {
            let of_file: Vec<OtherImport> = left.extract_if(.., |(of, _)| *of == file).map(|(_, one)| one).collect();
            let Some(mut within) = Within::of(db, self.reach.live, file, &of_file) else { return false };
            if of_file.iter().any(|one| one.is_given_on) && (within.is_every_body || within.is_every_function) {
                let takes_all = self.reach.files_with("*").filter(|(id, _)| self.reach.has_star(*id));
                within.files.extend(takes_all.map(|(id, _)| id));
            }
            let names: FxHashSet<Symbol> = of_file.iter().map(|one| Symbol::intern(&one.name)).collect();
            let has_to_do = |(read, of): &(&Read, &BodyNames)| {
                let own: FileId = read.place().file_id.original_file_respecting_includes(db).file_id(db);
                let is_every: bool = within.is_every_body || (within.is_every_function && matches!(read, Read::Body(_)));
                within.files.contains(&own) && (is_every || of.all.iter().any(|name| names.contains(name)))
            };
            let found: Vec<Read> = self.reach.made.names().iter().filter(has_to_do).map(|(read, _)| *read).collect();
            self.bodies(found);
        }
        true
    }

    /// Finds what calls a function that a type has by a `#[derive]`.
    fn derives(&mut self, derives: Vec<(ErasedAstId, OtherDerives)>) {
        for (ty, OtherDerives { functions, has_other_marker, .. }) in derives {
            let functions: FxHashSet<Symbol> = functions.into_iter().map(Symbol::intern).collect();
            let calls = |of: &BodyNames| of.types.contains(&ty) && of.all.iter().any(|name| functions.contains(name));
            let found: Vec<Read> = self.reach.made.names().iter().filter(|(_, of)| calls(of)).map(|(read, _)| *read).collect();
            self.bodies(found);
            self.redo.callers.extend(self.reach.made.users_of_type(self.reach.db, ty, has_other_marker));
            if has_other_marker {
                self.redo.reads.insert(Read::Type(ty));
                self.types.insert(ty);
            }
        }
    }

    /// `use Kind::*;` gives a new variant its name in place of something else.
    fn variants(&mut self, variants: Vec<(String, String)>) {
        for (name, variant) in variants {
            if self.reach.files_with(&name).any(|(file, _)| self.reach.has_star(file)) {
                self.meanings.insert(Symbol::intern(&variant));
            }
        }
    }

    /// Finds the other names of the types, and the constants that have to do
    /// with them.
    fn types(&mut self, names: Vec<String>) -> bool {
        let mut left: Vec<String> = names;
        let mut seen: FxHashSet<String> = FxHashSet::default();
        while let Some(name) = left.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            // For its size in the length of an array.
            self.values.insert(Symbol::intern(&name));
            for (_, user) in self.reach.in_files(&name, SearchFor::Types, |_, file, text| users_of_type(&name, file, text)) {
                match user {
                    User::Nothing => {}
                    User::Alias(other) => left.push(other),
                    User::Value(constant) => self.add(Cause::Value(Symbol::intern(&constant))),
                    User::Static(_) | User::Anything => return false,
                }
            }
        }
        true
    }

    /// Finds what gets its value from these statics.
    fn statics(&mut self, changed: Vec<StaticPlace>) -> bool {
        let mut left: Vec<StaticPlace> = changed;
        let mut seen: FxHashSet<StaticPlace> = FxHashSet::default();
        while let Some(of) = left.pop() {
            if !seen.insert(of.clone()) {
                continue;
            }
            for (file, (user, own)) in self.reach.in_files(&of.name, SearchFor::Statics, |_, file, text| users_of_static(&of.name, file, text)) {
                // Each page has a `PAGE`.
                if own.is_some_and(|own| StaticPlace::of(file, &own).as_ref() != Some(&of)) {
                    continue;
                }
                match user {
                    User::Nothing => {}
                    User::Value(constant) => self.add(Cause::Value(Symbol::intern(&constant))),
                    User::Static(of) => left.extend(self.static_in(file, &of)),
                    User::Alias(_) | User::Anything => return false,
                }
            }
        }
        true
    }

    /// Has it made again.
    fn static_in(&mut self, file: FileId, of: &ast::Static) -> Option<StaticPlace> {
        let places = Places::of(self.reach.db, self.reach.live, file);
        self.redo.reads.extend(places.all(of).map(Read::Value));
        StaticPlace::of(file, of)
    }
}
