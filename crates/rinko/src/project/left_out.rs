//! A project that was read without the crates its program does not go by
//! (`needed`).
//!
//! An edit can make one of them matter. Then all are read before anything is
//! said of the edit: a name that is not found, or a function that Rinko can't
//! make, may only be missing here. The same goes for an edit that uses something
//! which names what is not there: it may be another thing in truth.
//!
//! Reading them takes many seconds, so it is done beside the edits (`Stage`).

use std::mem;
use std::path::PathBuf;

use base_db::{Crate, all_crates};
use ide_db::RootDatabase;
use rustc_hash::{FxHashMap, FxHashSet};

use super::crates::{CrateFacts, Crates};
use super::load::Loaded;
use super::made::Made;
use super::prime;
use super::sources::{Broken, Sources, db_text};
use super::{Mistake, MistakeKind, Project, Start, Update, imports, needed};
use crate::world::Used;

/// Which of the project's crates are read, and what its code goes by.
#[derive(Default)]
pub struct LeftOut {
    /// By their places in `Answers::crates`. `None`: all are.
    places: Option<Vec<u32>>,
    /// Those that use one that was left out.
    lacking: FxHashSet<Crate>,
    /// What the code goes by. `None`: nobody wants to know, and it takes time.
    used: Option<Used>,
    /// Whether the next start knows which crates that is.
    is_noted: bool,
    stage: Stage,
    /// What Rinko could not make when the project was opened.
    limits: Vec<Mistake>,
    /// The files that say something else than the program does: how they were
    /// when it was made. `None`: the file is new.
    behind: FxHashMap<PathBuf, Option<String>>,
}

/// How far the crates that were left out have come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    OnDisk,
    /// In the database, where those the program goes by do not know of them:
    /// edits show as before.
    Apart,
    /// All is known of them that can be before the others know of them.
    Ready,
    /// The others know of them, and what that changes is being found out.
    Joining,
}

/// Work for a thread of its own (`Project::left_out_work`).
pub struct LeftOutWork {
    db: RootDatabase,
    /// Whether it takes the time that is left over.
    is_quiet: bool,
}

impl LeftOutWork {
    /// For `Project::left_out_done`. An edit stops it.
    pub fn run(self) -> bool {
        prime::prime(&self.db, &all_crates(&self.db), self.is_quiet)
    }
}

impl LeftOut {
    /// `all`: the crates that `places` are in. `loaded`: what was read of them.
    pub fn new(all: &Crates, places: Option<Vec<u32>>, loaded: &Loaded, notes_use: bool) -> LeftOut {
        LeftOut { lacking: lacking(all, places.as_deref(), loaded), places, used: notes_use.then(Used::default), ..LeftOut::default() }
    }

    pub fn places(&self) -> Option<Vec<u32>> {
        self.places.clone()
    }

    /// See `Source::known_use`.
    pub fn known_use(&self) -> Option<&Used> {
        self.used.as_ref()
    }
}

fn lacking(all: &Crates, places: Option<&[u32]>, loaded: &Loaded) -> FxHashSet<Crate> {
    let is_read = |place: &u32| places.is_none_or(|places| places.contains(place));
    let read = (0..).zip(&all.all).filter(|(place, _)| is_read(place)).zip(&loaded.crates);
    read.filter(|((_, one), _)| !one.uses.iter().all(|used| is_read(&used.which))).map(|(_, krate)| *krate).collect()
}

impl Sources {
    pub(super) fn has_left_out(&self) -> bool {
        self.left_out.places.is_some()
    }

    /// The crates that rust-analyzer has.
    pub(super) fn crates_read(&self) -> Crates {
        let places: Option<&[u32]> = self.left_out.places.as_deref().filter(|_| self.left_out.stage == Stage::OnDisk);
        self.answers.crates.only(places).into_owned()
    }

    /// Reads the crates that were left out, into the same database: all that is
    /// known of the others stays known.
    ///
    /// An error: the project has to be opened anew.
    fn read_left_out(&mut self) -> Result<(), String> {
        self.put_crates(&self.crates_read(), None)
    }

    /// Which crates to read when cargo has another answer. `old`: the crates of
    /// the last one. Where some of them were left out, only what is new is read,
    /// and what that or the project names.
    pub(super) fn places_after(&self, old: &Crates) -> Option<Vec<u32>> {
        let places: &[u32] = self.left_out.places.as_deref()?;
        let old: FxHashMap<&str, bool> = (0..).zip(&old.all).map(|(place, one)| (one.root_file.as_str(), places.contains(&place))).collect();
        let new: &[CrateFacts] = &self.answers.crates.all;
        let mut is_read: Vec<bool> = new.iter().map(|one| old.get(one.root_file.as_str()).copied().unwrap_or(true)).collect();
        let is_live = |one: &CrateFacts| self.metadata.live_folders.contains(&one.folder());
        for used in new.iter().filter(|one| is_live(one) || !old.contains_key(one.root_file.as_str())).flat_map(|one| &one.uses) {
            is_read[used.which as usize] = true;
        }
        let has_left_out: bool = is_read.contains(&false);
        has_left_out.then(|| (0..).zip(is_read).filter(|(_, is_read)| *is_read).map(|(place, _)| place).collect())
    }

    /// `places`: of the crates that are in the database now. `None`: all.
    pub(super) fn set_places(&mut self, places: Option<Vec<u32>>) {
        self.left_out.lacking = lacking(&self.answers.crates, places.as_deref(), &self.loaded);
        (self.left_out.places, self.left_out.stage) = (places, Stage::OnDisk);
    }

    /// Whether something in `used` names what is not there, perhaps because its
    /// crate was left out.
    pub(super) fn may_lack(&self, used: &Used) -> bool {
        let LeftOut { lacking, used: known, .. } = &self.left_out;
        let is_known = |item| known.as_ref().is_some_and(|known| known.unsure.contains(item));
        used.unsure.iter().any(|item| lacking.contains(&item.krate(&self.loaded.db)) && !is_known(item))
    }

    /// Forgets the steps of functions that only a round has built whose code
    /// nobody took: they can be made of names that were not there.
    pub(super) fn forget_unused(&self, made: &Made) {
        made.lasting.retain(|body| self.left_out.used.as_ref().is_some_and(|used| used.has_body(body)));
    }

    pub(super) fn take_used(&mut self, used: Used) {
        if let Some(known) = &mut self.left_out.used {
            self.left_out.is_noted &= used.items.is_empty();
            known.extend(used);
        }
    }

    /// Notes which crates the code goes by, for the next start. Not where some
    /// are left out already.
    pub(super) fn note_needed(&mut self) -> Result<(), String> {
        let has_to: bool = !self.has_left_out() && !mem::replace(&mut self.left_out.is_noted, true);
        let Some(used) = self.left_out.used.as_ref().filter(|_| has_to) else { return Ok(()) };
        let needed: FxHashSet<Crate> = needed::find(&self.loaded, &used.items);
        let all: &[CrateFacts] = &self.answers.crates.all;
        // Rust-analyzer tells crates apart by the file that each begins with.
        let files: FxHashSet<&str> = all.iter().zip(&self.loaded.crates).filter(|(_, krate)| needed.contains(krate)).map(|(one, _)| one.root_file.as_str()).collect();
        let places: Vec<u32> = (0..).zip(all).filter(|(_, one)| files.contains(one.root_file.as_str())).map(|(place, _)| place).collect();
        if self.answers.set_needed(places) { self.answers.keep(&self.metadata.rinko_folder(), &self.options) } else { Ok(()) }
    }

    /// Those that were noted are too few: from now on none are left out.
    fn refuse_needed(&mut self) -> Result<(), String> {
        self.answers.refuse_needed();
        self.answers.keep(&self.metadata.rinko_folder(), &self.options)
    }

    /// Notes how the files are that `take_edits_in` has another text for.
    fn note_behind(&mut self) {
        let Sources { loaded: Loaded { db, files, .. }, edits, left_out, .. } = self;
        for (path, _) in edits {
            let known = files.find(path);
            let path: PathBuf = known.map_or_else(|| path.clone(), |id| files.get(id).path.clone());
            left_out.behind.entry(path).or_insert_with(|| known.filter(|id| !files.is_gone(*id)).map(|id| db_text(db, id).to_string()));
        }
    }

    /// Whether a file has a `use` or an attribute that it did not have when the
    /// program was made, and that names something that is not there.
    pub(super) fn has_new_import(&self) -> bool {
        let rust = self.left_out.behind.iter().filter(|(path, _)| path.extension().is_some_and(|it| it == "rs"));
        rust.filter_map(|(path, old)| Some((self.loaded.files.find(path)?, old))).any(|(id, old)| imports::has_new_unknown(&self.loaded, id, old.as_deref().unwrap_or_default()))
    }
}

impl Project {
    /// How many of the project's crates were left out.
    pub fn left_out_count(&self) -> usize {
        self.sources.left_out.places.as_ref().map_or(0, |places| self.sources.answers.crates.all.len() - places.len())
    }

    /// What comes next to have the crates join that were left out. An edit stops
    /// the work, and this gives it once more. `None`: they have joined, or could.
    ///
    /// `may_join`: no edit waits its turn, or one waits for them. While they join
    /// no edit shows (`is_joining`). Without it the work takes only the time that
    /// the rest of the computer leaves over.
    ///
    /// An error: the project has to be opened anew.
    pub fn left_out_work(&mut self, may_join: bool) -> Result<Option<LeftOutWork>, String> {
        let Some(places) = self.sources.left_out.places() else { return Ok(None) };
        let sources: &mut Sources = &mut self.sources;
        let next: Stage = match sources.left_out.stage {
            Stage::OnDisk => {
                sources.load_crates(&sources.crates_read(), &sources.answers.crates.apart(&places), false)?;
                Stage::Apart
            }
            Stage::Ready if !may_join => return Ok(None),
            Stage::Ready => {
                let all: Crates = sources.answers.crates.clone();
                sources.load_crates(&all, &all, false)?;
                Stage::Joining
            }
            same => same,
        };
        sources.left_out.stage = next;
        Ok(Some(LeftOutWork { db: sources.loaded.db.clone(), is_quiet: !may_join }))
    }

    /// `is_done`: what the work of `left_out_work` returned.
    pub fn left_out_done(&mut self, is_done: bool) {
        match self.sources.left_out.stage {
            Stage::Apart if is_done => self.sources.left_out.stage = Stage::Ready,
            // What is not found out yet, the next edit asks for.
            Stage::Joining => self.sources.set_places(None),
            _ => {}
        }
    }

    /// Whether crates are joining, on another thread. `update` has to wait then.
    pub fn is_joining(&self) -> bool {
        self.sources.left_out.stage == Stage::Joining
    }

    /// Whether crates were left out that have not joined yet.
    pub fn has_left_out(&self) -> bool {
        self.sources.has_left_out()
    }

    /// Whether a program that started with `last` runs what the source says.
    pub fn is_same_as(&mut self, last: &Start) -> Result<bool, String> {
        Ok(last.lacks_of(&self.start()?).is_some_and(|lacks| lacks.functions.is_empty() && lacks.data.is_empty()))
    }

    /// After the first `update` of a project that was opened as `last` was.
    /// Where crates were left out and the program is another one for it, all are
    /// read, and from now on too. Returns the update as it is then.
    ///
    /// Needed because the program would run on with the one, and changes be made
    /// for the other.
    pub fn check_left_out(&mut self, last: &Start, update: Update) -> Result<Update, String> {
        if !self.sources.has_left_out() || self.is_same_as(last)? {
            return Ok(update);
        }
        self.sources.read_left_out()?;
        let update: Update = self.update();
        if self.is_same_as(last)? {
            // An error costs the next start its time, and nothing else.
            _ = self.sources.refuse_needed();
        }
        Ok(update)
    }

    /// Before the texts that wait are taken in.
    pub(super) fn note_behind(&mut self) {
        if self.sources.has_left_out() {
            self.sources.note_behind();
        }
    }

    /// `mistakes`: what is wrong with the source that the program has now.
    pub(super) fn forget_behind(&mut self, mistakes: &[Mistake]) {
        if mistakes.iter().all(|one| self.is_known_limit(one)) {
            self.sources.left_out.behind.clear();
        }
    }

    /// `mistakes`: those of the first update.
    pub(super) fn note_limits(&mut self, mistakes: &[Mistake]) {
        self.sources.left_out.limits = mistakes.iter().filter(|one| one.kind == MistakeKind::Limit).cloned().collect();
    }

    /// Whether what `update` found can come from a crate that was left out.
    pub(super) fn needs_all(&self, mistakes: &[Mistake], broken: &Broken, used: &Used) -> bool {
        if !self.sources.has_left_out() || !self.is_started {
            return false;
        }
        self.has_doubtful_mistake(mistakes, broken) || self.sources.may_lack(used) || self.sources.has_new_import()
    }

    /// Whether one of the mistakes may be none once all crates are there.
    fn has_doubtful_mistake(&self, mistakes: &[Mistake], broken: &Broken) -> bool {
        let new: Vec<&Mistake> = mistakes.iter().filter(|one| !self.is_known_limit(one)).collect();
        if new.is_empty() {
            return false;
        }
        // How a file is written has nothing to do with crates.
        let certain: Vec<Mistake> = self.sources.mistakes_before(Vec::new(), broken.clone());
        new.iter().any(|one| certain.iter().all(|other| one.place() != other.place()))
    }

    /// Whatever line it is in now.
    fn is_known_limit(&self, mistake: &Mistake) -> bool {
        self.sources.left_out.limits.iter().any(|one| mistake.kind == MistakeKind::Limit && (&one.function, &one.text) == (&mistake.function, &mistake.text))
    }
}
