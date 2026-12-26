//! The crates of a project that is open already: cargo has to be asked again
//! when a `Cargo.toml` changes, a build script, a macro, or source that Rinko
//! does not make code of.
//!
//! That takes from a second to minutes. So it is done on a thread of the
//! caller's, while edits go on, and what comes of it goes into the open
//! database: what stays the same stays known there, and the running program
//! can keep its values.
//!
//! A compiled crate whose source changes goes live that way (`compiled`). The
//! program starts again for that once, and the next change in the crate is one
//! like any other. Its code is made while the player without the crate is built:
//! what that one has is known before (`Compiled::without`).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use base_db::all_crates;
use rustc_hash::FxHashSet;

use super::answers::Answers;
use super::crates::Crates;
use super::crates_built::{CratesBuilt, build_player};
use super::files::{self, Known, LiveTexts};
use super::kept::{self, Seen};
use super::load::{self, Before};
use super::metadata::{CompiledPackage, Metadata, Options};
use super::once::listed;
use super::scripts::Prepared;
use super::sources::{Sources, db_text, plan_of, wrong_in_syntax};
use super::{OnStep, mistakes, prime};
use crate::player_build::{PlayerBuilt, PlayerPlan};
use crate::symbols::Compiled;
use crate::tools;
use crate::written::{self, Stamp};

/// Asks cargo about a project's crates, and builds them.
pub struct Question {
    options: Options,
    skipper: Option<PathBuf>,
    /// The player that is known.
    player: Option<Stamp>,
    /// Where a crate goes live and all else is as it was: cargo's last answer, and
    /// what the project's build scripts wrote. The program starts again with that.
    /// Whether the crate changes what they write is another question: to build them
    /// takes longer than all else.
    known: Option<(Answers, Prepared)>,
}

/// Cargo's answer.
pub struct NewCrates {
    built: CratesBuilt,
    /// Of the new player. `None`: it is still the same one, or not there yet.
    compiled: Option<Compiled>,
    /// Brings `CratesBuilt::player` when that is built.
    player: Option<PlayerToCome>,
}

pub type PlayerToCome = Receiver<Result<PlayerBuilt, String>>;

impl Question {
    /// `on_answer` gets the answer as soon as the project can go on with it. This one
    /// returns when the player is built too: call it on a thread of its own.
    pub fn ask(&self, on_step: OnStep<'_>, on_answer: impl FnOnce(Result<NewCrates, String>)) {
        let is_of_this_rust = |answers: &Answers| tools::rustc_version(&self.options.folder).is_ok_and(|rust| rust == answers.rust);
        let known = self.known.clone().filter(|(answers, _)| is_of_this_rust(answers));
        let Some((answers, prepared)) = known else { return on_answer(self.ask_cargo(on_step)) };
        let answer = || {
            let metadata: Metadata = Metadata::of(&answers.said, &self.options)?;
            let plan: PlayerPlan = plan_of(&metadata)?;
            let player: PlayerBuilt = PlayerBuilt::of(&plan, &metadata.rust);
            let prepared: Prepared = prepared.with_more_live(&metadata, &player);
            Ok((plan, CratesBuilt { answers, are_answers_new: false, metadata, player, prepared }))
        };
        let (plan, built) = match answer() {
            Ok(answer) => answer,
            Err(why) => return on_answer(Err(why)),
        };
        let (to_project, player) = mpsc::channel();
        on_answer(Ok(NewCrates { built, compiled: None, player: Some(player) }));
        // An error: nobody waits for it any more.
        _ = to_project.send(build_player(&plan, &self.options, on_step, |_, _| Ok(())).map(|(player, ())| player));
    }

    fn ask_cargo(&self, on_step: OnStep<'_>) -> Result<NewCrates, String> {
        let built: CratesBuilt = CratesBuilt::make(&self.options, self.skipper.as_deref(), true, on_step)?;
        let is_same: bool = Stamp::of(&built.player.program) == self.player;
        let compiled: Option<Compiled> = if is_same { None } else { Some(read_names(&built.player)?) };
        Ok(NewCrates { built, compiled, player: None })
    }
}

/// What a project knows about its crates between two answers of cargo.
#[derive(Default)]
pub struct CratesState {
    /// The files whose times the notes of the last answer hold, by `key`.
    named: FxHashSet<String>,
    /// The packages with one of those that Rinko makes no code of.
    others: Vec<PathBuf>,
    /// The player that the last answer gave.
    pub player: Option<Stamp>,
    /// The packages that go live with the next answer (`going_live`).
    going_live: Vec<String>,
    /// See `Sources::lacks_scripts`.
    lacks_scripts: bool,
    /// A file changed that the answer can depend on.
    may_differ: bool,
    /// Such a file has the name of a crate that a program was read without. Whether it
    /// is the program's takes half a second to say: all its files are read for that.
    may_name_more: bool,
    /// Cargo is asked at this moment, and writes `Cargo.lock` itself.
    is_asked: bool,
    /// The last question had no answer. What was in `Cargo.lock` after it:
    /// cargo writes that file itself.
    failed: Option<Seen>,
    /// Folders that cargo looked for something in, and whether with all in
    /// them.
    looked_in: Vec<(PathBuf, bool)>,
}

impl CratesState {
    pub fn new(player: &PlayerBuilt, prepared: &Prepared, metadata: &Metadata) -> CratesState {
        let notes = [Some(player.note.as_path()), prepared.note()].into_iter().flatten();
        let named: Vec<PathBuf> = notes.flat_map(written::files_in).collect();
        let others = metadata.other_folders().filter(|folder| named.iter().any(|file| files::is_in(file, folder)));
        CratesState { others: others.cloned().collect(), named: named.iter().map(|file| files::key(file)).collect(), player: Stamp::of(&player.program), ..CratesState::default() }
    }

    /// The files whose times the notes of the last answer hold.
    pub fn named(&self) -> impl Iterator<Item = PathBuf> {
        self.named.iter().map(PathBuf::from)
    }
}

impl Sources {
    /// Whether cargo has something else to say than it had. `question` asks it.
    pub fn has_other_crates(&mut self) -> bool {
        if !std::mem::take(&mut self.crates.may_differ) {
            return false;
        }
        let has_other_player: bool = self.has_other_player();
        self.crates.may_name_more &= has_other_player;
        let have_changed: bool = has_other_player || self.prepared.note().is_some_and(|note| !written::files_hold(note));
        if !have_changed && self.crates.failed.take().is_some() {
            // Put back as it was.
            self.take_wrong(&self.manifest(), Vec::new());
        }
        have_changed
    }

    /// Whether what it has to say can be of more than build scripts and macros.
    pub fn has_other_player(&self) -> bool {
        !self.has_same_answer() || !written::files_hold(&self.player.note)
    }

    fn has_same_answer(&self) -> bool {
        self.answers.still_holds() && (!self.crates.may_name_more || self.answers.crates.name_the_same())
    }

    /// The same after `take_crates`, for what changed while cargo was asked.
    pub fn has_other_crates_after(&mut self) -> bool {
        self.crates.may_differ = true;
        self.has_other_crates()
    }

    /// `skipper`: see `skip_checks`.
    pub fn question(&mut self, skipper: Option<&Path>) -> Question {
        self.crates.is_asked = true;
        let options = Options { changed: self.metadata.changed(), ..self.options.clone() };
        self.crates.going_live = self.changed_in_player();
        if !self.crates.going_live.is_empty() {
            let next: Vec<String> = Metadata::of(&self.answers.said, &options).map(|next| next.also_live).unwrap_or_default();
            self.crates.going_live.retain(|name| next.contains(name));
        }
        let known = (!self.crates.going_live.is_empty() && self.has_same_answer()).then(|| (self.answers.clone(), self.prepared.clone()));
        self.crates.lacks_scripts = known.is_some();
        Question { options, skipper: skipper.map(Path::to_path_buf), player: self.crates.player, known }
    }

    /// Whether the last answer left it open whether build scripts have to be built
    /// again. The next `question` asks that.
    pub fn lacks_scripts(&self) -> bool {
        self.crates.lacks_scripts
    }

    /// The packages that were compiled into the player, whose source changed since,
    /// and which go live with the answer to the last `question`.
    pub fn going_live(&self) -> &[String] {
        &self.crates.going_live
    }

    /// Those whose source changed since they were compiled into the player.
    fn changed_in_player(&self) -> Vec<String> {
        let mut names: Vec<String> = written::changed_in(&self.player.note).iter().filter_map(|file| self.metadata.package_of(file)).collect();
        names.sort();
        names.dedup();
        names
    }

    /// Takes cargo's answer in. Returns why the player is another one now, when
    /// it is: what was made for the old one is of no use then. And the player, when
    /// it is still to come: `take_player` has to follow before anything else but a
    /// round.
    ///
    /// An error: the project has to be opened anew.
    pub fn take_crates(&mut self, answer: Result<NewCrates, String>) -> Result<(Option<String>, Option<PlayerToCome>), String> {
        self.crates.is_asked = false;
        let NewCrates { built, compiled, player: to_come } = match answer {
            Ok(new) => new,
            Err(said) => {
                self.crates.lacks_scripts = false;
                self.crates.failed = Some(kept::see([self.metadata.workspace_root.join("Cargo.lock")]));
                self.crates.looked_in = looked_in(&said);
                self.take_wrong(&self.manifest(), mistakes::of_cargo(&said, &self.options.folder, &self.manifest()));
                return Ok((None, None));
            }
        };
        self.take_wrong(&self.manifest(), Vec::new());
        if built.answers.rust != self.answers.rust {
            return Err("it is built with another Rust now".into());
        }
        let names: Vec<String> = std::mem::take(&mut self.crates.going_live);
        let went_live: bool = !names.is_empty();
        let compiled: Option<Compiled> = compiled.or_else(|| to_come.is_some().then(|| self.compiled.without(&crate_names(&built.metadata.live_packages()))));
        let new_player: Option<String> = compiled.map(|compiled| {
            self.compiled = compiled;
            match went_live {
                true => format!("you changed {}, and your next changes there will show at once", listed(&names)),
                false => why_new(&self.metadata.compiled, &built.metadata.compiled),
            }
        });
        self.crates = CratesState { lacks_scripts: self.crates.lacks_scripts, may_name_more: self.crates.may_name_more, ..CratesState::new(&built.player, &built.prepared, &built.metadata) };
        let is_same_answer: bool = (&built.answers.said, &built.answers.crates) == (&self.answers.said, &self.answers.crates);
        let has_same_crates: bool = new_player.is_none() && is_same_answer && built.prepared.has_same_settings(&self.prepared);
        let known: Crates = self.crates_read();
        let before: Answers = std::mem::replace(&mut self.answers, built.answers);
        (self.metadata, self.player) = (built.metadata, built.player);
        self.are_answers_new = true;
        if has_same_crates {
            // All that is known of the project stays.
            self.prepared.take_own(built.prepared);
            self.take_written();
        } else {
            self.prepared = built.prepared;
            // A crate that went live goes by others than it did, and then all code
            // would be made a second time.
            let places: Option<Vec<u32>> = if went_live { None } else { self.places_after(&before.crates) };
            self.put_crates(&known, places)?;
        }
        // Saved after the scripts had run for this answer. Only the old ones ran
        // for it since.
        let changed: Vec<PathBuf> = self.changed_for_scripts().collect();
        changed.iter().try_for_each(|file| self.file_changed(file))?;
        Ok((new_player, to_come))
    }

    /// Takes in the player that was still to come. `false`: it has other functions
    /// than it was taken for, and all code has to be made again.
    ///
    /// An error: the project has to be opened anew.
    pub fn take_player(&mut self, to_come: &PlayerToCome) -> Result<bool, String> {
        self.player = to_come.recv().map_err(|_| "nobody built the program")??;
        let compiled: Compiled = read_names(&self.player)?;
        let is_as_expected: bool = self.compiled == compiled;
        self.compiled = compiled;
        let CratesState { others, named, player, .. } = CratesState::new(&self.player, &self.prepared, &self.metadata);
        // Some of those files may have changed meanwhile.
        self.crates.may_differ = true;
        (self.crates.others, self.crates.named, self.crates.player) = (others, named, player);
        Ok(is_as_expected)
    }

    /// Gives rust-analyzer the crates as cargo and the build scripts have them
    /// now. `known`: those it has. `places`: which to read (`LeftOut`).
    ///
    /// An error: the project has to be opened anew.
    pub(super) fn put_crates(&mut self, known: &Crates, places: Option<Vec<u32>>) -> Result<(), String> {
        let crates: Crates = self.answers.crates.only(places.as_deref()).into_owned();
        self.load_crates(known, &crates, true)?;
        prime::prime(&self.loaded.db, &all_crates(&self.loaded.db), false);
        self.syntax = wrong_in_syntax(&self.loaded);
        self.set_places(places);
        self.digests.clear();
        self.searched = Default::default();
        self.reaches_all = true;
        Ok(())
    }

    /// Has the database hold these crates, in the place of `known`.
    /// `has_new_live`: whether there can be files that nobody told of.
    ///
    /// An error: the project has to be opened anew.
    pub(super) fn load_crates(&mut self, known: &Crates, crates: &Crates, has_new_live: bool) -> Result<(), String> {
        // What a script wrote counts as it is on disk, everything else as an
        // editor has it.
        let is_written = |path: &Path| self.prepared.scripts.values().any(|script| files::is_in(path, &script.out_dir));
        let texts: LiveTexts = self.loaded.files.live().filter(|(_, path)| !is_written(path)).map(|(id, path)| (path.to_path_buf(), db_text(&self.loaded.db, id).to_string())).collect();
        let known = Known { live: Some(&texts), has_new_live, library: self.answers.library_for(&self.player.program), crates: Some(known) };
        let before = Before { db: std::mem::take(&mut self.loaded.db), files: std::mem::take(&mut self.loaded.files), macros: self.loaded.macros.take() };
        self.loaded = load::load(before, crates, &self.metadata, &self.prepared, None, &known)?;
        Ok(())
    }

    /// The project's own `Cargo.toml`.
    fn manifest(&self) -> PathBuf {
        self.metadata.folder().join("Cargo.toml")
    }

    /// Notes when a change of this file can make cargo say something else.
    pub(super) fn note_for_crates(&mut self, path: &Path) {
        let name: &str = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        let is_toml_or_rust = || matches!(path.extension().and_then(|it| it.to_str()), None | Some("rs" | "toml" | "lock"));
        // Git and editors write into theirs all the time.
        let is_in_hidden = || path.strip_prefix(&self.metadata.workspace_root).unwrap_or(path).iter().filter_map(|part| part.to_str()).any(|part| part.starts_with('.') && part != ".cargo");
        let may_name_more: bool = self.answers.crates.may_be_named_in(path);
        let counts: bool = match &self.crates.failed {
            _ if name == "Cargo.lock" && self.crates.is_asked => false,
            Some(lock) if name == "Cargo.lock" => kept::changed(lock).is_some(),
            // Whatever cargo missed can be there now: a crate's folder too.
            Some(_) => is_toml_or_rust() && !is_in_hidden(),
            None => matches!(name, "Cargo.toml" | "Cargo.lock" | "build.rs" | "rust-toolchain.toml" | "rust-toolchain") || path.parent().is_some_and(|folder| folder.ends_with(".cargo")) || self.crates.named.contains(&files::key(path)) || may_name_more,
        };
        if name.starts_with("rust-toolchain") {
            tools::forget_rustc();
        }
        self.crates.may_differ |= counts;
        self.crates.may_name_more |= may_name_more;
    }

    /// The folders in which something can change that `note_for_crates` waits
    /// for, and whether with all in them.
    pub(super) fn watched_for_crates(&self) -> Vec<(PathBuf, bool)> {
        let others = self.crates.others.iter().map(|folder| (folder.clone(), true));
        others.chain([(self.metadata.workspace_root.clone(), false)]).chain(self.crates.looked_in.iter().cloned()).collect()
    }
}

fn read_names(player: &PlayerBuilt) -> Result<Compiled, String> {
    Compiled::read(&player.names).map_err(|why| format!("{}: {why}", player.names.display()))
}

/// As source names them: `gogo_ui` for `gogo-ui@0.7.2`.
fn crate_names(packages: &[String]) -> Vec<String> {
    packages.iter().map(|package| package.split('@').next().unwrap_or_default().replace('-', "_")).collect()
}

/// Where cargo would find what it says it lacks: the folder of each
/// `Cargo.toml` it names, or the nearest one above that is there.
fn looked_in(said: &str) -> Vec<(PathBuf, bool)> {
    let manifests = said.split('`').skip(1).step_by(2).map(Path::new).filter(|path| path.is_absolute() && path.ends_with("Cargo.toml"));
    let folders = manifests.filter_map(Path::parent).filter_map(|folder| match folder.is_dir() {
        true => Some((folder.to_path_buf(), true)),
        false => Some((folder.ancestors().find(|above| above.is_dir())?.to_path_buf(), false)),
    });
    folders.collect()
}

/// Why the program starts again where no crate came, left or has another
/// version.
pub const CRATES_REBUILT: &str = "the crates your app uses were rebuilt";

/// Why the program can't take what the crates changed, for a person.
fn why_new(old: &[CompiledPackage], new: &[CompiledPackage]) -> String {
    let same = |one: &CompiledPackage, all: &[CompiledPackage]| all.iter().find(|other| other.package == one.package).cloned();
    let mut why: Vec<String> = Vec::new();
    for now in new {
        match same(now, old) {
            None => why.push(format!("your app now uses `{}`", now.package)),
            Some(before) if before.version != now.version => why.push(format!("`{}` is now {}", now.package, now.version)),
            Some(before) if before.features != now.features => why.push(format!("`{}` now has other features", now.package)),
            Some(_) => {}
        }
    }
    why.extend(old.iter().filter(|before| same(before, new).is_none()).map(|before| format!("your app no longer uses `{}`", before.package)));
    why.dedup();
    if why.is_empty() { CRATES_REBUILT.to_string() } else { why.join(", ") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_program_has_its_reason() {
        let package = |package: &str, version: &str, features: &[&str]| CompiledPackage { package: package.into(), version: version.into(), path: None, git: None, features: features.iter().map(ToString::to_string).collect(), run: None };
        let old = [package("log", "0.4.29", &[]), package("rand", "0.9.2", &["std"]), package("serde", "1.0.230", &[])];
        let why = |new: &[CompiledPackage]| why_new(&old, new);
        let with = |at: usize, one: CompiledPackage| old.iter().enumerate().map(|(index, old)| if index == at { one.clone() } else { old.clone() }).collect::<Vec<_>>();
        assert_eq!(why(&[old.as_slice(), &[package("itoa", "1.0.19", &[])]].concat()), "your app now uses `itoa`");
        assert_eq!(why(&with(1, package("rand", "0.10.0", &["std"]))), "`rand` is now 0.10.0");
        assert_eq!(why(&with(1, package("rand", "0.9.2", &[]))), "`rand` now has other features");
        assert_eq!(why(&old[..2]), "your app no longer uses `serde`");
        assert_eq!(why(&old), CRATES_REBUILT);
    }

    #[test]
    fn what_cargo_missed_is_waited_for() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-looked-in-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("units")).unwrap();
        let said = |name: &str| format!("error: failed to load manifest for dependency `{name}`\n\nCaused by:\n  failed to read `{}`\n", folder.join(name).join("Cargo.toml").display());
        assert_eq!(looked_in(&said("units")), [(folder.join("units"), true)]);
        assert_eq!(looked_in(&said("not/there")), [(folder.clone(), false)]);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
