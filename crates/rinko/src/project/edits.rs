//! Changes of the project's files, up to where rust-analyzer has them.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use base_db::{Crate, Env};
use hir::db::read_included_files;
use hir_def::nameres::crate_def_map;
use hir_expand::HirFileId;
use ide_db::{ChangeWithProcMacros, RootDatabase};
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::AstNode;
use vfs::FileId;

use super::change::{self, Digest};
use super::files::{self, Files, TakenIn};
use super::load::Loaded;
use super::made::Made;
use super::mistakes::{self, Mistake};
use super::reach::{CratesOfFiles, Edited, Reach, with_users};
use super::redo::Redo;
use super::scripts::{Prepared, Script};
use super::sources::{Sources, db_text, parsed, parsed_in_program, places_of_tests};
use crate::world::CrateSet;
use crate::written;

impl Sources {
    /// A file or a folder on disk was written, made, renamed or deleted.
    ///
    /// An error: the project has to be opened anew.
    pub fn file_changed(&mut self, path: &Path) -> Result<(), String> {
        // Cargo and Rinko write there all the time.
        let target_dir: &Path = &self.metadata.target_dir;
        if files::is_in(path, target_dir) && !files::is_in(self.metadata.folder(), target_dir) {
            return Ok(());
        }
        self.note_for_crates(path);
        self.new_bytes.extend(self.loaded.files.new_bytes(|file| files::is_in(file, path)));
        for file in self.loaded.files.touched_at(path, &self.loaded.live_folders) {
            self.read_again(&file);
        }
        self.run_scripts_for(path)
    }

    fn read_again(&mut self, file: &Path) {
        let known: Option<bool> = self.loaded.files.find(file).map(|id| self.loaded.files.get(id).is_live);
        if known.unwrap_or_else(|| self.loaded.files.is_awaited(file) || self.loaded.live_folders.iter().any(|folder| folder.has(file))) {
            match files::read_saved(file) {
                Ok(text) => {
                    self.take_wrong(file, Vec::new());
                    self.take_edit(file.to_path_buf(), text);
                }
                // A picture beside the source, which no code takes for text.
                Err(_) if known.is_none() && !files::is_rust(file) => {}
                Err(why) => self.take_wrong(file, vec![Mistake::of_file(file, why)]),
            }
        }
    }

    /// Takes in the source that changed on disk while nobody watched it.
    /// Returns what else changed, for `file_changed`.
    pub fn look_again(&mut self) -> Vec<PathBuf> {
        let known: Vec<PathBuf> = self.loaded.files.live().map(|(_, path)| path.to_path_buf()).collect();
        let new: Vec<PathBuf> = self.loaded.live_folders.iter().flat_map(files::list).filter(|path| self.loaded.files.find(path).is_none()).collect();
        for path in known.into_iter().chain(new) {
            let text: Option<String> = files::read_text(&path);
            self.take_edit(path, text);
        }
        self.new_bytes.extend(self.loaded.files.new_bytes(|_| true));
        let of_player: Vec<PathBuf> = written::changed_in(&self.player.note);
        self.changed_for_scripts().chain(self.answers.changed().map(PathBuf::from)).chain(of_player).collect()
    }

    /// What build scripts watch and have not run for, the newest file of each.
    pub(super) fn changed_for_scripts(&self) -> impl Iterator<Item = PathBuf> {
        let is_outdated = |script: &&Script| script.watched_time() != script.ran_for;
        self.prepared.scripts.values().filter(is_outdated).filter_map(|script| script.newest_watched().cloned())
    }

    /// Texts that an editor has and the disk has not. The last of a file counts.
    pub fn unsaved(&self) -> Vec<(PathBuf, String)> {
        let live = self.loaded.files.live().map(|(id, path)| (path, db_text(&self.loaded.db, id)));
        let taken = live.filter(|(path, text)| files::read_text(path).is_some_and(|saved| saved != *text)).map(|(path, text)| (path.to_path_buf(), text.to_string()));
        // Those that Rinko panicked over are still here.
        let waiting = self.edits.iter().filter_map(|(path, text)| Some((path.clone(), text.clone()?)));
        taken.chain(waiting).collect()
    }

    /// Runs the build scripts that watch this file, and takes in what they
    /// wrote.
    fn run_scripts_for(&mut self, path: &Path) -> Result<(), String> {
        let mut has_other_settings: bool = false;
        let mut written: Vec<(PathBuf, String)> = Vec::new();
        let mut said: Vec<(PathBuf, Vec<Mistake>)> = Vec::new();
        for folder in &self.metadata.live_folders {
            let Some(script) = self.prepared.scripts.get_mut(folder).filter(|script| script.watched.iter().any(|watched| files::is_in(path, watched))) else { continue };
            let before: Script = script.clone();
            let file: PathBuf = folder.join("build.rs");
            if let Err(why) = script.run(folder, &self.metadata, &self.prepared.cfg) {
                said.push((file.clone(), mistakes::of_cargo(&why, folder, &file)));
                continue;
            }
            said.push((file, Vec::new()));
            has_other_settings |= !script.has_same_settings(&before);
            self.has_new_c_code |= !script.linked.is_empty();
            written.extend(script.new_texts());
            // The pictures of a page: the source that names them stays the same.
            self.new_bytes.extend(self.loaded.files.new_bytes(|file| files::is_in(file, &script.out_dir)));
            // Costs the next start a run of the script, and nothing else.
            _ = self.prepared.save();
        }
        written.into_iter().for_each(|(file, text)| self.take_edit(file, Some(text)));
        said.into_iter().for_each(|(file, mistakes)| self.take_wrong(&file, mistakes));
        if self.has_new_c_code {
            self.loaded.libraries.look_again();
        }
        if has_other_settings { self.put_crates(&self.crates_read(), self.left_out.places()) } else { Ok(()) }
    }

    /// Takes in what the project's build scripts wrote when cargo ran them.
    pub(super) fn take_written(&mut self) {
        let scripts: Vec<&Script> = self.metadata.live_folders.iter().filter_map(|folder| self.prepared.scripts.get(folder)).collect();
        let written: Vec<(PathBuf, String)> = scripts.iter().flat_map(|script| files::texts_in(&script.out_dir, UNIX_EPOCH)).collect();
        self.new_bytes.extend(self.loaded.files.new_bytes(|file| scripts.iter().any(|script| files::is_in(file, &script.out_dir))));
        if scripts.iter().any(|script| !script.linked.is_empty()) {
            self.has_new_c_code = true;
            self.loaded.libraries.look_again();
        }
        written.into_iter().for_each(|(file, text)| self.take_edit(file, Some(text)));
    }

    /// Gives rust-analyzer the new texts. Returns what of `made` they can have
    /// changed.
    pub fn take_edits_in(&mut self, made: &Made) -> Redo {
        self.has_other_wrong = false;
        let Loaded { db, files, live, absent, .. } = &mut self.loaded;
        let env_of = |path: &Path| env_at(db, live, path);
        let mut change = ChangeWithProcMacros::default();
        let mut redo: Redo = if std::mem::take(&mut self.reaches_all) { Redo::everything() } else { Redo::default() };
        let before = Before { modules: modules_of(db, live), crates_of_files: CratesOfFiles::new(db, live) };
        // With how each was. `None`: rust-analyzer did not have it.
        let mut edited: Vec<(FileId, Option<Digest>)> = Vec::new();
        let mut deleted: Vec<(FileId, Digest)> = Vec::new();
        // Those that are no source of their own.
        let mut others: Vec<PathBuf> = Vec::new();
        let mut has_other_files: bool = false;
        let mut seen: FxHashSet<String> = FxHashSet::default();
        // From the end: of two texts for one file the later one counts.
        let mut waiting: Vec<(PathBuf, Option<String>)> = std::mem::take(&mut self.edits);
        while let Some((path, text)) = waiting.pop() {
            if !seen.insert(files::key(&path)) {
                continue;
            }
            let known: Option<FileId> = files.find(&path);
            let Some(text) = text else {
                if let Some(id) = known.filter(|id| files.set_gone(*id)) {
                    has_other_files = true;
                    change.change_file(id, None);
                    let digest: Option<Digest> = self.digests.remove(&id);
                    self.searched.forget(id);
                    self.syntax.remove(&id);
                    absent.remove(&id);
                    match files::is_rust(&path) {
                        true => deleted.push((id, digest.unwrap_or_else(|| digest_of(db, live, id)))),
                        false => others.push(path),
                    }
                }
                continue;
            };
            let before: Option<FileId> = known.filter(|id| !files.is_gone(*id));
            if before.is_some_and(|id| db_text(db, id) == text) {
                continue;
            }
            let id: FileId = known.unwrap_or_else(|| files.add(&path, true));
            if files::is_rust(&path) {
                self.searched.forget(id);
                edited.push((id, before.map(|id| self.digests.remove(&id).unwrap_or_else(|| digest_of(db, live, id)))));
                let TakenIn { there, absent: missing, bytes } = files::taken_in(&path, &text, &env_of);
                let new = there.into_iter().chain(files::files_of_modules(&path, &text)).filter(|one| files.find(one).is_none_or(|id| files.is_gone(id)) && !waiting.iter().any(|(path, _)| files::key(path) == files::key(one)));
                let new: Vec<(PathBuf, Option<String>)> = new.map(|one| (files::read_text(&one), one)).map(|(text, one)| (one, text)).collect();
                waiting.extend(new);
                missing.iter().for_each(|one| files.add_awaited(one));
                absent.insert(id, missing);
                files.add_taken_in(bytes.iter().map(|(_, named)| named));
            } else {
                others.push(path);
            }
            has_other_files |= files.set_has_text(id);
            change.change_file(id, Some(text));
        }
        if has_other_files {
            change.set_roots(vec![files.live_root()]);
        }
        // Their length is in the types of the code that includes them.
        if !self.new_bytes.is_empty() {
            read_included_files(db);
        }
        db.apply_change(change);

        // Only now: source that came with them can be what names them.
        let new: Vec<FileId> = edited.iter().filter(|(_, old)| old.is_none()).map(|(id, _)| *id).collect();
        let crates_of_files = CratesOfFiles::new(db, live);
        // As a module of tests: the program has no code of it.
        let is_no_code = |id: FileId| before.crates_of_files.of(id).is_empty() && crates_of_files.of(id).is_empty();
        others.extend(edited.iter().map(|(id, _)| *id).chain(deleted.iter().map(|(id, _)| *id)).filter(|id| is_no_code(*id)).map(|id| files.get(id).path.clone()));
        for path in &others {
            let crates: CrateSet = crates_that_take_in(db, files, &self.prepared, path, &new, &crates_of_files);
            if !crates.is_empty() {
                redo.add(Redo::everything_of(with_users(db, live, crates)));
            }
        }
        if std::mem::take(&mut self.has_new_c_code) {
            redo.callers.extend(made.that_load());
        }
        redo.add(self.reach_of(edited, deleted, &before, &crates_of_files, made));
        redo.callers.extend(self.in_world(|world| made.with_others_before_main(world)));
        redo
    }

    /// `edited`: with how each was. `None`: rust-analyzer did not have it.
    fn reach_of(&mut self, edited: Vec<(FileId, Option<Digest>)>, deleted: Vec<(FileId, Digest)>, before: &Before, crates_of_files: &CratesOfFiles, made: &Made) -> Redo {
        let Loaded { db, files, live, .. } = &self.loaded;
        let mut found = Edited::default();
        let new_bytes: Vec<String> = std::mem::take(&mut self.new_bytes);
        let mut is_known: bool = !new_bytes.iter().any(|file| files.is_named_by_macro(Path::new(file)));
        // Of the files that are others now.
        let mut crates: CrateSet = if is_known { CrateSet::default() } else { CrateSet::ALL };
        // Returns whether the program has or had code of the file.
        let mut note = |id: FileId| {
            let mut of_file: CrateSet = crates_of_files.of(id);
            of_file.add(before.crates_of_files.of(id));
            crates.add(of_file);
            !of_file.is_empty()
        };
        let places: Vec<(FileId, Vec<u32>)> = if new_bytes.is_empty() { Vec::new() } else { places_of_bytes(db, files, live, &new_bytes) };
        for (id, at) in places {
            if note(id) {
                is_known &= change::at_macros(db_text(db, id), &at).is_some_and(|these| found.add(db, live, id, these));
            }
        }

        // Those that another file has a `mod` for now, or has none for any more.
        let modules: FxHashMap<FileId, HirFileId> = modules_of(db, live);
        let is_same = |id: &FileId| !files.is_gone(*id) && edited.iter().all(|(edited, _)| edited != id);
        let came = modules.keys().filter(|id| !before.modules.contains_key(id)).map(|id| (*id, None));
        let went = before.modules.iter().filter(|(id, _)| !modules.contains_key(id)).map(|(id, file)| (*id, Some(*file)));
        for (id, gone) in came.chain(went).filter(|(id, _)| is_same(id)) {
            note(id);
            let digest: &Digest = self.digests.entry(id).or_insert_with(|| digest_of(db, live, id));
            self.has_other_tests |= digest.has_tests;
            is_known &= match gone {
                Some(file) => found.add_gone(id, file, digest),
                None => found.add_changed(db, live, id, &Digest::default(), digest),
            };
        }
        for (id, old) in deleted {
            self.has_other_tests |= old.has_tests;
            if note(id) {
                is_known &= before.modules.get(&id).is_some_and(|file| found.add_gone(id, *file, &old));
            }
        }
        let edited_files: Vec<FileId> = edited.iter().map(|(id, _)| *id).collect();
        for (id, old) in edited {
            let new: Digest = digest_of(db, live, id);
            self.has_other_tests |= new.has_tests || old.as_ref().is_some_and(|old| old.has_tests);
            if note(id) {
                is_known &= match (old, before.modules.get(&id), modules.contains_key(&id)) {
                    (Some(old), Some(file), false) => found.add_gone(id, *file, &old),
                    (Some(old), Some(_), true) | (Some(old), None, false) => found.add_changed(db, live, id, &old, &new),
                    _ => found.add_changed(db, live, id, &Digest::default(), &new),
                };
            }
            self.digests.insert(id, new);
            let wrong = mistakes::in_syntax(db, files, id);
            match wrong.is_empty() {
                true => _ = self.syntax.remove(&id),
                false => _ = self.syntax.insert(id, wrong),
            }
        }
        let crates: CrateSet = with_users(db, live, crates);
        if !(is_known && found.add_users_of_aliases(db, live, files, |id| crates_of_files.of(id).has_one_of(crates))) {
            return Redo::everything_of(crates);
        }
        Reach { db, live, files, made, edited: edited_files, searched: &self.searched, crates_of_files, crates }.of(found)
    }
}

/// What the source was before an edit.
struct Before {
    /// `modules_of`.
    modules: FxHashMap<FileId, HirFileId>,
    crates_of_files: CratesOfFiles,
}

/// The files that are modules of the project's crates.
fn modules_of(db: &RootDatabase, live: &[Crate]) -> FxHashMap<FileId, HirFileId> {
    let modules = live.iter().flat_map(|krate| crate_def_map(db, *krate).modules());
    modules.filter_map(|(_, module)| module.origin.file_id()).map(|file| (file.file_id(db), file.into())).collect()
}

fn digest_of(db: &RootDatabase, live: &[Crate], id: FileId) -> Digest {
    let file: HirFileId = hir::Semantics::new(db).attach_first_edition(id).into();
    let mut digest: Digest = Digest::of(&parsed_in_program(db, live, id), file.ast_id_map(db));
    digest.has_tests |= !places_of_tests(db, live, id).is_empty();
    digest
}

/// The source files that take in one of `bytes` (`Sources::new_bytes`) by
/// `include_bytes!`, each with where it does.
fn places_of_bytes(db: &RootDatabase, files: &Files, live: &[Crate], bytes: &[String]) -> Vec<(FileId, Vec<u32>)> {
    let source = files.live().filter(|(_, path)| files::is_rust(path)).map(|(id, path)| (id, path, db_text(db, id)));
    let naming = source.filter(|(.., text)| text.contains("include_bytes!")).map(|(id, path, text)| {
        let named = files::taken_in(path, text, &|path: &Path| env_at(db, live, path)).bytes;
        (id, named.into_iter().filter(|(_, named)| bytes.contains(&files::key(named))).map(|(at, _)| at).collect::<Vec<u32>>())
    });
    naming.filter(|(_, at)| !at.is_empty()).collect()
}

/// The crates whose source can have the text of this file in it, by
/// `include_str!` or a macro of its own. A build script also writes files for
/// itself, and the crate that does it can be live and name them.
///
/// `new`: files whose code is new too.
fn crates_that_take_in(db: &RootDatabase, files: &Files, prepared: &Prepared, path: &Path, new: &[FileId], crates_of_files: &CratesOfFiles) -> CrateSet {
    if files.is_named_by_macro(path) {
        return CrateSet::ALL;
    }
    let Some((name, at)) = path.file_name().and_then(|name| name.to_str()).and_then(|name| Some((name, name.rfind('.')?))) else { return CrateSet::ALL };
    let mut env = prepared.scripts.values().flat_map(|script| &script.env);
    if env.any(|(_, value)| value.contains(name)) {
        return CrateSet::ALL;
    }
    let sources = files.live().filter(|(id, path)| files::is_rust(path) && !new.contains(id)).map(|(id, _)| id);
    let mut found = CrateSet::default();
    sources.filter(|id| db_text(db, *id).contains(&name[at..]) && change::names_file_in_macro(parsed(db, *id).syntax(), name)).for_each(|id| found.add(crates_of_files.of(id)));
    found
}

/// What `env!` gives in a file of a live crate.
fn env_at(db: &RootDatabase, live: &[Crate], path: &Path) -> Env {
    let within = |env: &Env, name: &str| env.get(name).filter(|folder| files::is_in(path, Path::new(folder))).map_or(0, |folder| folder.len());
    let all = live.iter().map(|one| one.env(db)).max_by_key(|env| within(env, "CARGO_MANIFEST_DIR").max(within(env, "OUT_DIR")));
    all.cloned().unwrap_or_default()
}
